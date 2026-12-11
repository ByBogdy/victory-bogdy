use std::path::Path;

use anyhow::{Context, Result};

use crate::{Console, Unimplemented};

pub fn run(
    exe: &Path,
    unimplemented: Unimplemented,
    strict: bool,
    execute: bool,
    console: Console,
    stream_budget: Option<u64>,
    card_budget: Option<u64>,
    title_args: &[String],
) -> Result<()> {
    use std::sync::Arc;
    use bogdy_hle::{HleResolver, HostPolicy};
    use bogdy_loader::{BindReport, UnimplementedPolicy, WithTitleDlls};

    // Before anything else lands below 4 GiB: room for the title's
    // 32-bit graphics heap (`BOGDY_LOW_WINDOW_MB`).
    if execute {
        bogdy_hle::modules::xmem::reserve_low_window();
        // The AMD driver's shader cache folder size, for a boot that stops
        // with the address space below 4 GiB full (`BOGDY_DXC_CACHE_LOG`).
        bogdy_hle::modules::xmem::log_dxc_cache();
        // An unsupported card (RDNA1 and older) ends the run with a message
        // and exit code 78 (`bogdy_gpu::unsupported`).
        bogdy_hle::unsupported::arm();
    }
    // A title that relaunched itself: the old process must be gone first.
    bogdy_hle::modules::lifecycle::wait_for_previous();
    let cfg = bogdy_core::Config::load()?;
    let original = std::fs::read(exe).with_context(|| format!("reading {}", exe.display()))?;
    let prepared = bogdy_loader::prepare(&original)?;
    let hash = prepared.original_hash.to_hex();
    let build = bogdy_game::identify(&hash);
    match build {
        Some(build) => println!("build          {} ({hash})", build.label),
        None => println!("build          unknown ({hash})"),
    }

    let images = cfg.cache_subdir("images")?;
    bogdy_hle::modules::d3d12x::use_shader_cache(cfg.cache_subdir("shaders")?);
    // Our replacement shaders, before the title starts.
    bogdy_hle::modules::d3d12x::shader_replace::open().map_err(anyhow::Error::msg)?;
    // DirectStorage's decoded results, beside the translations.
    bogdy_hle::modules::dstorage::use_cache(cfg.cache_subdir("dstorage")?);
    let image = bogdy_loader::load(&prepared, &images)?;
    // The title's watchdog is fed while a draw or dispatch waits for its
    // pipeline (`bogdy_gpu::pipeline`, "wait for every pipeline").
    if let Some(heartbeat) = bogdy_loader::watchdog_heartbeat(image.base(), &prepared.original_hash) {
        bogdy_hle::modules::d3d12x::feed_watchdog_at(heartbeat);
    }
    quiet_title_watchdog(image.base(), &prepared.original_hash);
    // The program is mapped from the copy `load` wrote: the file's bytes
    // and their patched copy are not read again, and were held for the
    // whole run (two blocks of 114.7 MB each for the title, in
    // physical memory: one run's memory map).
    drop(prepared);
    drop(original);
    bogdy_hle::runtime::set_main_image(image.base());
    bogdy_hle::runtime::set_image_path(image.base(), exe);
    bogdy_hle::modules::kernel::set_title_args(exe, title_args);
    println!(
        "mapped at      {:#x} (preferred {:#x})",
        image.base(),
        image.info().image_base
    );
    let resolver = HleResolver::new(if strict {
        HostPolicy::none()
    } else {
        HostPolicy::default()
    });
    let wanted = |dll: &str| title_dll(&resolver.host, dll);
    let title_dir = exe.parent().unwrap_or(Path::new("."));
    // A missing manifest leaves id 0 and no storage quota.
    let manifest =
        std::fs::read_to_string(title_dir.join("MicrosoftGame.config")).unwrap_or_default();
    let title = bogdy_hle::runtime::Title::from_manifest(&manifest);
    let storage = cfg.data_subdir(&format!("{:08X}/storage", title.id))?;
    println!(
        "title          {:08X}, storage {} ({} MB)",
        title.id,
        storage.display(),
        title.storage_bytes >> 20
    );
    // The console's fixed drives: the package as `G:`, temporary files `T:`.
    bogdy_hle::modules::files::mount_at('G', title_dir);
    let temp = cfg.data_subdir(&format!("{:08X}/temp", title.id))?;
    bogdy_hle::modules::files::mount_at('T', &temp);
    bogdy_hle::runtime::set_title(bogdy_hle::runtime::Title { storage, ..title });
    bogdy_hle::console::set(match console {
        Console::SeriesX => bogdy_hle::console::Console::SeriesX,
        Console::SeriesS => bogdy_hle::console::Console::SeriesS,
    });
    println!("console        {}", bogdy_hle::console::current().name());
    bogdy_hle::cardmem::ask(card_budget.map(|mb| mb << 20));
    let imports = image.info().imports.iter().chain(&image.info().delay_imports);
    let absent = absent_title_dlls(imports.map(|m| m.dll.as_str()), |name| title_dir.join(name).is_file());
    if !absent.is_empty() {
        anyhow::bail!(
            "missing game file(s) in {dir}: {files}. They are part of the game itself: check that the selected              folder is the one with the game's .exe, that your antivirus has not quarantined them, and restore              them from your own copy. / Faltan archivos del juego en {dir}: {files}.",
            dir = title_dir.display(),
            files = absent.join(", "),
        );
    }
    let dlls = bogdy_loader::load_title_dlls(image.info(), title_dir, &images, &wanted)?;
    for (name, dll) in &dlls {
        println!("title dll      {name} at {:#x}", dll.base());
        bogdy_hle::runtime::set_image_path(dll.base(), &title_dir.join(name));
    }

    let policy = match unimplemented {
        Unimplemented::Trap => UnimplementedPolicy::Trap,
        Unimplemented::Zero => UnimplementedPolicy::ReturnZero,
    };
    let with_dlls = WithTitleDlls {
        inner: &resolver,
        dlls: &dlls,
    };
    // The title's Bink exports go through the intro skip
    // (`VICTORY_SKIP_INTRO`, read when a video opens; they only forward
    // while it is off).
    let with_dlls = bogdy_hle::modules::bink::SkipIntro { inner: &with_dlls };
    let show = |name: &str, report: BindReport| {
        println!(
            "bound          {name}: {} hle, {} host, {} title, {} missing",
            report.hle,
            report.host,
            report.title,
            report.missing.len()
        );
        for m in &report.missing {
            println!("  missing      {}!{}", m.dll, m.symbol);
        }
    };
    for (name, dll) in &dlls {
        show(name, dll.bind_imports(&with_dlls, policy)?);
    }
    let exe_name = exe.file_name().unwrap_or_default().to_string_lossy();
    show(&exe_name, image.bind_imports(&with_dlls, policy)?);
    if !execute {
        println!("not executing (pass --execute to start the title)");
        return Ok(());
    }
    // Native PlayStation button prompts (Cross / Circle / Square / Triangle / L1-R2 / Touchpad)
    // and PC Keyboard key-cap prompts:
    //   BOGDY_PROMPTS=auto (default):
    //     BOGDY_CONTROLS=auto: follow the last device used, prompts already on
    //       screen included (key caps after a key or the mouse; PlayStation
    //       symbols after a DualSense/DS4; stock Xbox prompts after another
    //       pad). Until anything is used, as below. Idea: larp #3135, #5365.
    //     otherwise, chosen once at start (idea: larp fe27a174):
    //       BOGDY_CONTROLS=mnk                      -> keyboard key caps
    //       a DualSense/DS4 pad is connected        -> PlayStation prompts
    //       BOGDY_CONTROLS=pad, or an XInput pad    -> stock Xbox prompts
    //       no controller at all                    -> keyboard key caps
    //   BOGDY_PROMPTS=playstation|ps|dualsense: force PlayStation prompts
    //   BOGDY_PROMPTS=keys|keycaps|keyboard|kb: force PC keyboard key-cap prompts
    //   BOGDY_PROMPTS=xbox|pad: keep stock Xbox prompts
    {
        use bogdy_game::prompts::Style;
        let asked = prompts_asked(std::env::var("BOGDY_PROMPTS").ok().as_deref());
        let at_start = match asked {
            PromptsAsked::Auto => auto_prompt_style(),
            PromptsAsked::Xbox => None,
            PromptsAsked::Forced(style) => Some(style),
        };
        let live = asked == PromptsAsked::Auto
            && bogdy_hle::modules::gameinput::mouse::controls_mode()
                == bogdy_hle::modules::gameinput::mouse::ControlsMode::Auto;
        let plan: Option<(Vec<Style>, bogdy_game::prompts::hook::Pick, &str)> = if live {
            Some((
                vec![Style::KeyCaps, Style::PlayStation],
                Box::new(move || follow_last_input(bogdy_hle::modules::gameinput::last_input(), at_start)),
                "Following the last device used",
            ))
        } else {
            at_start.map(|style| {
                let label = match style {
                    Style::PlayStation => "PlayStation symbols",
                    Style::KeyCaps => "Keyboard key caps",
                };
                let pick: bogdy_game::prompts::hook::Pick = Box::new(move || Some(style));
                (vec![style], pick, label)
            })
        };
        if let Some((styles, pick, label)) = plan {
            if styles.contains(&Style::KeyCaps) && bogdy_hle::modules::gameinput::mouse::mnk_enabled() {
                bogdy_game::prompts::use_bound_keys(
                    bogdy_hle::modules::gameinput::mouse::bound_keys(),
                );
            }

            if let Some(b) = build {
                match unsafe { bogdy_game::prompts::hook::install(&image, b.key_prompts, styles, pick) } {
                    Ok(()) => println!("prompts        {label}: hook placed"),
                    Err(refused) => println!("prompts        {label}: {refused}"),
                }
            }
        }
        bogdy_hle::modules::gameinput::install_dualsense_triggers();
    }
    // Which processors title threads run on, before anything starts one.
    bogdy_hle::modules::placement::start();
    // The settings file before the hooks that read it.
    bogdy_hle::settings::load(bogdy_hle::runtime::title().settings_file());
    if let Some(res) = bogdy_hle::settings::requested_resolution() {
        crate::hooks::ui_pool_for_resolution(
            &hash,
            image.base(),
            matches!(console, Console::SeriesS),
            res,
        );
        crate::hooks::mode_list_for_resolution(&hash, image.base(), res);
    }
    bogdy_loader::report_crashes();
    bogdy_loader::log_crashes_to(temp.with_file_name("crashes.log"));
    // A console close or Ctrl+C named in the log (v1.0.1: a run ended silently).
    crate::console_ctrl::watch();
    bogdy_hle::modules::kernel::report_host_aborts();
    bogdy_hle::runtime::use_console_timers();
    // Every thread's stack when the title stops for good (the stall observer).
    bogdy_hle::modules::d3d12x::stacks_at_stall(bogdy_loader::dump_stacks);
    // Where the CPU goes, per thread (`BOGDY_CPU_REPORT=1`; unset: nothing; larp #5406).
    bogdy_hle::cpureport::install(image.base(), image.info().size_of_image as usize);
    #[cfg(feature = "diagnostics")]
    diagnostics();
    // Before any hook: it aims the title's instructions at moved arrays, and a detour's copy of some would not follow.
    crate::subrender::recording_threads(&hash, image.base());
    bvh_builder(&image, &hash)?;
    crate::hooks::constant_uploads(&hash, image.base());
    crate::hooks::fence_wait(&hash, image.base());
    crate::hooks::tint_lookup_exit(&hash, image.base());
    crate::hooks::audio_mix_unlock(&hash, image.base());
    crate::hooks::capacities(&hash, image.base());
    crate::pieces::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    crate::hooks::stream_pager(&hash, image.base(), stream_budget.map(|mb| mb << 20)).map_err(anyhow::Error::msg)?;
    crate::mips::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    crate::hooks::streamed_final(&hash, image.base());
    crate::hooks::render_phases(&hash, image.base());
    crate::hooks::render_phases_create(&hash, image.base());
    crate::hooks::reflex(&hash, image.base());
    crate::hooks::global_tables(&hash, image.base());
    crate::hooks::descriptor_tables(&hash, image.base());
    crate::hooks::wcheap_final(&hash, image.base());
    dlss(&hash, &image)?;
    crate::hooks::view_pool_free(&hash, image.base());
    crate::hooks::stream_band_choice(&hash, image.base());
    crate::hooks::settings(&hash, image.base());
    crate::hooks::lod_scale(&hash, image.base());
    crate::hooks::lod_scales(&hash, image.base());
    crate::hooks::first_person(&hash, image.base());
    crate::hooks::population(&hash, image.base());
    crate::hooks::rain_height_range(&hash, image.base());
    // The title's range allocator: slot ensure under its lock, -1 never a free node (xmem #466).
    crate::range_allocator::install(&hash, image.base());
    // The mouse on the world map (build 1.0.2.1 only), before the title runs.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { bogdy_hle::mapmouse::install(image.base()) };
    crate::copyback::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    #[cfg(feature = "diagnostics")]
    crate::hooks::mip_counts(&hash, image.base());
    #[cfg(feature = "diagnostics")]
    crate::hooks::speech(&hash, image.base());
    crate::hooks::video_planes(&hash, image.base());
    crate::heap_events::heap_events(&hash, image.base());
    // Direct 1:1 mouse camera (`BOGDY_MOUSE_CAMERA=direct`), before the title runs.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { bogdy_hle::mousehook::install(image.base()) };
    // Keyboard driving, the vehicle camera auto-center switch and the
    // pilot-seat keys (ported from larp, Darner lineage).
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { bogdy_hle::vehicle::install(&hash, image.base()) };
    let late = LateDlls {
        host: resolver.host.clone(),
        title_dir: title_dir.to_owned(),
        cache_dir: images,
        policy,
        mapped: std::sync::Mutex::new(dlls.clone()),
        lock: LoaderLock::default(),
    };
    bogdy_hle::runtime::set_title_dll_loader(Box::new(move |file| {
        late.load(file, show).map_err(|e| format!("{e:#}"))
    }));
    // SAFETY: imports are bound; from here on we run title code.
    let main = unsafe { Arc::new(image).spawn_main(dlls, bogdy_hle::modules::placement::title_main_thread)? };
    let code = main
        .join()
        .map_err(|_| anyhow::anyhow!("title main thread panicked"))??;
    println!("title exited with {code}");
    Ok(())
}

/// The title's calls into the console's ray-tracing structure builder
/// (`XboxBvhBuilder.dll`) go to `bogdy_gpu::bvh`, which answers the prebuild with the host's
/// sizes and the build, rehydrate and copy calls with host structures alone (the prebuild with
/// the DLL's own when the host has no ray tracing), and the title's structure memory is the
/// layer's buffers (`crate::hooks::bvh_memory`). Only if all four imports are there and both
/// memory functions are detoured; else no import is touched (a detour placed runs the function
/// as it was), and nothing builds the title's structures.
fn bvh_builder(image: &bogdy_loader::LoadedImage, hash: &str) -> Result<()> {
    use bogdy_hle::bvh;
    const DLL: &str = "xboxbvhbuilder";
    const PREBUILD: &str = "?GetRaytracingAccelerationStructurePrebuildInfo@XboxBvhBuilder@@";
    let imports = [
        (PREBUILD, bvh::prebuild as *const () as usize),
        ("?BuildRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@", bvh::build as *const () as usize),
        ("?RehydrateRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@", bvh::rehydrate as *const () as usize),
        ("?CopyRaytracingAccelerationStructure@XboxBvhBuilder@@", bvh::copy as *const () as usize),
    ];
    // All four first: one missing, or bound to nothing (the prebuild's is called without host
    // ray tracing), leaves every slot as it was.
    let bound = |symbol: &str| image.bound_import(DLL, symbol).is_some_and(|(_, at)| at != 0);
    if let Some((missing, _)) = imports.iter().find(|(symbol, _)| !bound(symbol)) {
        tracing::warn!("hook: none for the ray-tracing structure builder: no bound import {missing}");
        return Ok(());
    }
    if !crate::hooks::bvh_memory(hash, image.base()) {
        tracing::warn!("hook: none for the ray-tracing structure builder: its structure memory's functions are not detoured");
        return Ok(());
    }
    let mut console_prebuild = 0;
    for (symbol, entry) in imports {
        let original = image.hook_import(DLL, symbol, entry)?;
        if symbol == PREBUILD {
            console_prebuild = original.unwrap_or(0);
        }
        tracing::debug!("hook: {symbol} (host ray tracing)");
    }
    bvh::now_hooked(console_prebuild);
    Ok(())
}

/// Unless `BOGDY_UPSCALER=off`: the title's FidelityFX upscaler is answered
/// by DLSS or FSR (`bogdy_gpu::dlss`, `bogdy_gpu::fsr`): the four
/// FidelityFX imports go to the layer and the title's upscaler pick is
/// detoured to the FidelityFX path. Everything is checked first (the build's
/// hooks, the imports, NGX and AMD's runtime on the host device); each of
/// the two missing is said, and with neither the title is left as it is.
fn dlss(hash: &str, image: &bogdy_loader::LoadedImage) -> Result<()> {
    use bogdy_hle::dlss;
    if !dlss::wanted() {
        return Ok(());
    }
    let not_used = |why: &str| {
        println!("dlss           not used: {why}");
        dlss::not_used(why);
    };
    const DLL: &str = "amd_fidelityfx_loader_xbox";
    let Some(mode) = bogdy_game::hooks::hooks(hash).and_then(|h| h.upscaler_mode) else {
        not_used("no hooks for this build (the upscaler's pick)");
        return Ok(());
    };
    let imports = [
        ("ffxCreateContext", dlss::create_context as *const () as usize),
        ("ffxDestroyContext", dlss::destroy_context as *const () as usize),
        ("ffxDispatch", dlss::dispatch as *const () as usize),
        ("ffxQuery", dlss::query as *const () as usize),
    ];
    if let Some((missing, _)) = imports.iter().find(|(symbol, _)| image.bound_import(DLL, symbol).is_none()) {
        not_used(&format!("no import {missing}"));
        return Ok(());
    }
    // Each upscaler readied by itself: one missing leaves the other.
    let mut ready = false;
    for (upscaler, name, prepared) in [(dlss::DLSS, "DLSS", dlss::prepare()), (dlss::FSR, "FSR", bogdy_hle::fsr::prepare())] {
        match prepared {
            Ok(line) => {
                println!("dlss           {name}: {line}");
                ready = true;
            }
            Err(why) => {
                println!("dlss           {name} not there: {why}");
                dlss::missing(upscaler, &why);
            }
        }
    }
    if !ready {
        not_used("neither DLSS nor FSR is there");
        return Ok(());
    }
    // The imports first: only the FidelityFX path calls them, and it is not
    // taken until the pick is detoured. The console's FidelityFX code is
    // never called.
    for (symbol, entry) in imports {
        image.hook_import(DLL, symbol, entry)?;
        tracing::debug!("hook: {symbol} (BOGDY_UPSCALER)");
    }
    if crate::hooks::upscaler_mode(image.base(), &mode) {
        // Frame generation goes by the upscaler dispatch's inputs.
        crate::hooks::camera_source(hash, image.base());
        // Each generator's answer: NGX's where DLSS's prepare made it
        // ready, AMD's where its runtime loads (`bogdy_hle::ffx::prepare`).
        for line in bogdy_hle::dlssfg::prepare() {
            println!("dlss           {line}");
        }
    }
    Ok(())
}

/// The debugging aids (README): scheduled stack dumps.
#[cfg(feature = "diagnostics")]
fn diagnostics() {
    bogdy_loader::dump_stacks_on_schedule();
    bogdy_hle::modules::audio::timing_probe();
}

/// DLLs the host or our runtime provide are never taken from the title.
fn title_dll(host: &bogdy_hle::HostPolicy, dll: &str) -> bool {
    !host.allows(dll) && !bogdy_hle::registry().iter().any(|m| m.serves(dll))
}

/// Title DLLs the title loads itself (`LoadLibrary`) that nothing imports,
/// e.g. The title's upscaler behind its FidelityFX loader.
struct LateDlls {
    host: bogdy_hle::HostPolicy,
    title_dir: std::path::PathBuf,
    cache_dir: std::path::PathBuf,
    policy: bogdy_loader::UnimplementedPolicy,
    /// Every title DLL mapped so far, to bind new ones against.
    mapped: std::sync::Mutex<Vec<(String, bogdy_loader::LoadedImage)>>,
    lock: LoaderLock,
}

impl LateDlls {
    /// Every `LoadLibrary` of the title comes here first. Returns a title
    /// image called `file`, mapping it and the title DLLs it needs first,
    /// binding them and running their `DllMain` on the calling thread, as
    /// the Windows loader would; `None` if `file` is no title image.
    fn load(
        &self,
        file: &str,
        show: impl Fn(&str, bogdy_loader::BindReport),
    ) -> Result<Option<usize>> {
        use bogdy_hle::runtime::{forget_image, image_named, set_image_path};
        // Waits while another thread initialises a DLL; a `DllMain` that
        // loads another DLL re-enters.
        self.lock.hold(|| {
            if let Some(base) = image_named(file) {
                return Ok(Some(base));
            }
            let new = {
                let mut mapped = self.mapped.lock().unwrap_or_else(|e| e.into_inner());
                let wanted = |dll: &str| title_dll(&self.host, dll) && image_named(dll).is_none();
                let new = bogdy_loader::load_title_dll(
                    file,
                    &self.title_dir,
                    &self.cache_dir,
                    &wanted,
                )?;
                let hle = bogdy_hle::HleResolver::new(self.host.clone());
                let old = bogdy_loader::WithTitleDlls {
                    inner: &hle,
                    dlls: &mapped,
                };
                let resolver = bogdy_loader::WithTitleDlls {
                    inner: &old,
                    dlls: &new,
                };
                // As at startup: Bink imports of DLLs loaded later too.
                let resolver = bogdy_hle::modules::bink::SkipIntro { inner: &resolver };
                for (name, dll) in &new {
                    println!(
                        "title dll      {name} at {:#x} (loaded by the title)",
                        dll.base()
                    );
                    show(name, dll.bind_imports(&resolver, self.policy)?);
                    set_image_path(dll.base(), &self.title_dir.join(name));
                }
                // Visible before their `DllMain`s run, which may load more.
                mapped.extend(new.iter().cloned());
                new
            };
            let failed = new.iter().enumerate().find_map(|(i, (name, dll))| {
                // SAFETY: bound above, dependencies attached first.
                let attached = unsafe { dll.attach() };
                attached
                    .err()
                    .map(|e| (i, e.context(format!("attaching {name}"))))
            });
            let Some((i, error)) = failed else {
                return Ok(new.last().map(|(_, dll)| dll.base()));
            };
            // As `LoadLibrary` does when a `DllMain` fails: detach what this
            // load attached (the failed one too) and unmap all of it.
            let bases: Vec<_> = new.iter().map(|(_, d)| d.base()).collect();
            self.mapped
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|(_, d)| !bases.contains(&d.base()));
            for (_, done) in new[..=i].iter().rev() {
                // SAFETY: attached (or failing to) on this thread just now.
                unsafe { done.detach() };
            }
            for (_, dll) in new {
                forget_image(dll.base());
                // SAFETY: detached, and no title code holds it yet.
                unsafe { dll.unload() };
            }
            Err(error)
        })
    }
}

/// The Windows loader lock's shape: one thread at a time, re-entered by
/// the thread that holds it.
#[derive(Default)]
struct LoaderLock {
    owner: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    free: std::sync::Condvar,
}

impl LoaderLock {
    fn hold<T>(&self, f: impl FnOnce() -> T) -> T {
        let me = std::thread::current().id();
        let lock = || self.owner.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut owner = lock();
            while owner.0.is_some_and(|o| o != me) {
                owner = self.free.wait(owner).unwrap_or_else(|e| e.into_inner());
            }
            *owner = (Some(me), owner.1 + 1);
        }
        let result = f();
        let mut owner = lock();
        owner.1 -= 1;
        if owner.1 == 0 {
            owner.0 = None;
            self.free.notify_one();
        }
        result
    }
}

/// `BOGDY_TITLE_WATCHDOG=0` (larp 59bffbb, from VIctory-NVIDIA aee4c45a):
/// the title's watchdog is told to quit. It ends the process when its
/// heartbeat has not changed for 30 one-second ticks, by writing to address
/// 0 (`+0x23cf683`, which reads as a crash, often after `+0x2215c35`); the
/// layer feeds the heartbeat while pipelines are made, but a stall elsewhere
/// (stream-in, a long driver call) still trips it. The flag is set again
/// every half second, as the title may clear it while it starts. Only on
/// the retail 1.0.2.1 executable and only when the trap bytes are where
/// they were found. Off by default: with it a real hang stays a hang
/// instead of ending.
fn quiet_title_watchdog(base: usize, hash: &blake3::Hash) {
    let asked = std::env::var("BOGDY_TITLE_WATCHDOG").is_ok_and(|v| v.trim() == "0");
    if !asked {
        return;
    }
    let Some(flag) = bogdy_loader::watchdog_quit_flag(base, hash) else {
        tracing::warn!("BOGDY_TITLE_WATCHDOG=0: the title's watchdog is not where it is in 1.0.2.1; left alone");
        return;
    };
    tracing::info!("BOGDY_TITLE_WATCHDOG=0: the title's 30 s watchdog is told to quit");
    let started = std::thread::Builder::new().name("bogdy-watchdog-off".to_owned()).spawn(move || {
        loop {
            // SAFETY: a byte of the image's writable data (the flag the
            // watchdog reads), found by `watchdog_quit_flag`.
            let byte = unsafe { &*(flag as *const std::sync::atomic::AtomicU8) };
            byte.fetch_or(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
    if let Err(error) = started {
        tracing::warn!(%error, "BOGDY_TITLE_WATCHDOG=0: the title's watchdog could not be told to quit");
    }
}

/// Libraries the game ships beside its executable and cannot start without.
const TITLE_LIBRARIES: [&str; 4] =
    ["libHttpClient.GDK.dll", "Bink2Scarlett.dll", "XboxBvhBuilder.dll", "amd_fidelityfx_loader_xbox.dll"];

/// Those of [`TITLE_LIBRARIES`] the executable imports and the folder does not have.
fn absent_title_dlls<'a>(imports: impl Iterator<Item = &'a str>, there: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let imports: Vec<String> = imports.map(str::to_ascii_lowercase).collect();
    TITLE_LIBRARIES
        .into_iter()
        .filter(|name| imports.contains(&name.to_ascii_lowercase()) && !there(name))
        .collect()
}

#[cfg(test)]
mod title_library_tests {
    use super::*;

    #[test]
    fn names_only_imported_libraries_that_are_not_there() {
        let imports = ["kernel32.dll", "libhttpclient.gdk.dll", "bink2scarlett.dll"];
        let absent = absent_title_dlls(imports.into_iter(), |name| name == "Bink2Scarlett.dll");
        assert_eq!(absent, ["libHttpClient.GDK.dll"]);
        assert!(absent_title_dlls(imports.into_iter(), |_| true).is_empty());
    }
}

/// What `BOGDY_PROMPTS` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PromptsAsked {
    /// `auto`, and unset, empty or unknown.
    Auto,
    /// `xbox` (or `pad`): the title's own prompts.
    Xbox,
    /// `playstation` (`ps`, `dualsense`) or `keys` (`keycaps`, `keyboard`, `kb`).
    Forced(bogdy_game::prompts::Style),
}

/// `BOGDY_PROMPTS`: trimmed, case ignored; an unknown word is `auto` with a
/// warning. `pad` is another name for `xbox` (idea: larp fix/prompts-pad-alias).
fn prompts_asked(value: Option<&str>) -> PromptsAsked {
    use bogdy_game::prompts::Style;
    let Some(word) = value.map(|v| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty()) else {
        return PromptsAsked::Auto;
    };
    match word.as_str() {
        "auto" => PromptsAsked::Auto,
        "xbox" | "pad" => PromptsAsked::Xbox,
        "playstation" | "ps" | "dualsense" => PromptsAsked::Forced(Style::PlayStation),
        "keys" | "keycaps" | "keyboard" | "kb" => PromptsAsked::Forced(Style::KeyCaps),
        other => {
            tracing::warn!(
                value = other,
                "BOGDY_PROMPTS: unknown value ignored (auto, xbox, pad, playstation, ps, dualsense, keys, keycaps, keyboard, kb)"
            );
            PromptsAsked::Auto
        }
    }
}

/// The prompt style `BOGDY_PROMPTS=auto` picks at start: key caps when
/// mouse & keyboard is asked for (`BOGDY_CONTROLS=mnk`) or no controller is
/// connected, PlayStation symbols for a DualSense/DS4, else the stock Xbox
/// prompts (`None`). Idea: larp fe27a174.
fn auto_prompt_style() -> Option<bogdy_game::prompts::Style> {
    use bogdy_hle::modules::gameinput::{self, mouse::ControlsMode};
    let mode = gameinput::mouse::controls_mode();
    let style = pick_prompt_style(mode, gameinput::playstation_pad_present, gameinput::xinput_pad_present);
    tracing::info!(
        controls = match mode {
            ControlsMode::Mnk => "mnk",
            ControlsMode::Pad => "pad",
            ControlsMode::Auto => "auto",
        },
        style = match style {
            Some(bogdy_game::prompts::Style::KeyCaps) => "key caps",
            Some(bogdy_game::prompts::Style::PlayStation) => "PlayStation",
            None => "Xbox",
        },
        "prompts: BOGDY_PROMPTS=auto picked the button style at start"
    );
    style
}

/// What `BOGDY_PROMPTS=auto` shows under `BOGDY_CONTROLS=auto` for the last
/// device used: key caps for the keyboard and mouse, PlayStation symbols for
/// a native DualSense/DS4, and for another pad (XInput or SDL, which do not
/// say what it is) PlayStation symbols when a PlayStation pad was there at
/// start, else the stock Xbox prompts (`None`). `at_start` until anything is
/// used. Idea: larp #3135.
fn follow_last_input(
    last: Option<bogdy_hle::modules::gameinput::LastInput>,
    at_start: Option<bogdy_game::prompts::Style>,
) -> Option<bogdy_game::prompts::Style> {
    use bogdy_game::prompts::Style;
    use bogdy_hle::modules::gameinput::LastInput;
    match last {
        None => at_start,
        Some(LastInput::KeyboardMouse) => Some(Style::KeyCaps),
        Some(LastInput::PlayStationPad) => Some(Style::PlayStation),
        Some(LastInput::Pad) => (at_start == Some(Style::PlayStation)).then_some(Style::PlayStation),
    }
}

/// [`auto_prompt_style`]'s choice; the pad checks are asked only when needed
/// (an empty XInput slot is slow to answer).
fn pick_prompt_style(
    mode: bogdy_hle::modules::gameinput::mouse::ControlsMode,
    playstation_pad: impl FnOnce() -> bool,
    xinput_pad: impl FnOnce() -> bool,
) -> Option<bogdy_game::prompts::Style> {
    use bogdy_game::prompts::Style;
    use bogdy_hle::modules::gameinput::mouse::ControlsMode;
    if mode == ControlsMode::Mnk {
        Some(Style::KeyCaps)
    } else if playstation_pad() {
        Some(Style::PlayStation)
    } else if mode == ControlsMode::Pad || xinput_pad() {
        None
    } else {
        Some(Style::KeyCaps)
    }
}

#[cfg(test)]
mod prompt_style_tests {
    use super::{PromptsAsked, follow_last_input, pick_prompt_style, prompts_asked};
    use bogdy_game::prompts::Style;
    use bogdy_hle::modules::gameinput::LastInput;
    use bogdy_hle::modules::gameinput::mouse::ControlsMode;

    #[test]
    fn prompts_variable_maps_each_word_to_its_style() {
        let asked = |v: &str| prompts_asked(Some(v));
        assert_eq!(prompts_asked(None), PromptsAsked::Auto, "unset");
        assert_eq!(asked("auto"), PromptsAsked::Auto);
        assert_eq!(asked("xbox"), PromptsAsked::Xbox);
        assert_eq!(asked(" Pad "), PromptsAsked::Xbox);
        for v in ["playstation", "ps", "dualsense", " PS "] {
            assert_eq!(asked(v), PromptsAsked::Forced(Style::PlayStation), "{v:?}");
        }
        for v in ["keys", "keycaps", "keyboard", "kb", "Keys\r"] {
            assert_eq!(asked(v), PromptsAsked::Forced(Style::KeyCaps), "{v:?}");
        }
    }

    #[test]
    fn prompts_variable_reads_empty_and_unknown_as_auto() {
        for v in ["", "key", "playstation5", "1"] {
            assert_eq!(prompts_asked(Some(v)), PromptsAsked::Auto, "{v:?}");
        }
    }

    #[test]
    fn mouse_and_keyboard_asked_for_shows_key_caps_even_with_pads() {
        assert_eq!(pick_prompt_style(ControlsMode::Mnk, || true, || true), Some(Style::KeyCaps));
    }

    #[test]
    fn playstation_pad_shows_playstation_symbols() {
        assert_eq!(pick_prompt_style(ControlsMode::Auto, || true, || false), Some(Style::PlayStation));
        assert_eq!(pick_prompt_style(ControlsMode::Pad, || true, || false), Some(Style::PlayStation));
    }

    #[test]
    fn xbox_pad_or_pad_mode_keeps_xbox_prompts() {
        assert_eq!(pick_prompt_style(ControlsMode::Auto, || false, || true), None);
        assert_eq!(pick_prompt_style(ControlsMode::Pad, || false, || false), None);
    }

    #[test]
    fn no_controller_shows_key_caps() {
        assert_eq!(pick_prompt_style(ControlsMode::Auto, || false, || false), Some(Style::KeyCaps));
    }

    #[test]
    fn mnk_never_asks_about_pads() {
        let style = pick_prompt_style(
            ControlsMode::Mnk,
            || panic!("PlayStation check asked"),
            || panic!("XInput check asked"),
        );
        assert_eq!(style, Some(Style::KeyCaps));
    }

    #[test]
    fn auto_prompts_follow_the_last_device_used() {
        for at_start in [None, Some(Style::KeyCaps), Some(Style::PlayStation)] {
            assert_eq!(follow_last_input(None, at_start), at_start, "nothing used yet");
            assert_eq!(follow_last_input(Some(LastInput::KeyboardMouse), at_start), Some(Style::KeyCaps));
            assert_eq!(follow_last_input(Some(LastInput::PlayStationPad), at_start), Some(Style::PlayStation));
        }
        assert_eq!(follow_last_input(Some(LastInput::Pad), Some(Style::KeyCaps)), None);
        assert_eq!(follow_last_input(Some(LastInput::Pad), None), None);
        assert_eq!(follow_last_input(Some(LastInput::Pad), Some(Style::PlayStation)), Some(Style::PlayStation));
    }
}
