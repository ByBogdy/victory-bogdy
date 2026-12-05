[CmdletBinding()]
param([string]$GameDirectory, [string]$Executable, [switch]$InspectOnly, [string]$LogDirectory,
    [ValidateSet('alpha','amd-preload-v1')][string]$CacheProfile='amd-preload-v1',
    [ValidateSet('series-x','series-s')][string]$Console='series-s',
    [switch]$SkipPreparation, [switch]$TextureNoWait,
    [ValidateSet('baseline','portable')][string]$PerformanceProfile='baseline',
    [switch]$FsrUpscale, [switch]$FsrFrameGeneration,
    [ValidateSet('quality','balanced','performance','ultra-quality')][string]$FsrQuality='quality',
    [string]$FidelityFxDirectory,
    [switch]$FrameGenerationStartOff,
    # Start without PC FSR (the title's own picture) when AMD's PC SDK is missing, instead of stopping (the AMD launcher passes it).
    [switch]$FsrFallback,
    [ValidateRange(50,97)][Nullable[int]]$TextureRoomPercent,
    [ValidateRange(0,8192)][Nullable[int]]$TextureTargetReserveMB,
    # The host's wait for pipelines per title frame, in ms (VICTORY_PIPELINE_WAIT_MS; unset: the runtime's own 500).
    [ValidateRange(0,30000)][Nullable[int]]$PipelineWaitMs,
    [ValidateSet('profile','direct')][string]$RecordingMode='profile',
    [switch]$AllowTearing, [switch]$NoConsole, [switch]$NoDiscordPresence,
    # Series X picture: the title's own 2560x1440 output, its scene drawn at 1920x1080 or at 1440p;
    # 1080p-fsr: the 1080p scene upscaled to 1440p by AMD's PC FSR (1.33x), frame generation optional.
    [ValidateSet('default','1080p-to-1440p','native-1440p','1080p-fsr')][string]$Picture='default',
    # The F1 menu's saved choices (applied over this launcher's own unless -IgnoreSavedSettings).
    [string]$SettingsFile, [switch]$IgnoreSavedSettings,
    # Texture filtering: 16x where the title already filters anisotropically (the default since beta16B), or the title's own.
    [ValidateSet('title','16')][string]$Anisotropy='16',
    # Comparison runs only: a fixed, named set of runtime switches (see docs/PERFORMANCE_EXPERIMENTS.md).
    # (No comments inside this ValidateSet: the AMD launcher reads its names from the text.)
    [ValidateSet('none','ro-off','beta8-defaults','fewer-threads','listed-batch','beta10-extra','fault-ask-old','sky-log','force-linear','stale-off','stale-old','textures-extra','sky-sharp',
        'cutscene-24','cap-20','cap-30','latency-2','room-real','early-list-old','rdna4-cull-keep','plane-pin-old','head-map-old',
        'pool-pipelines4','pool-thin4','pool-under3','pool-land2','cpu-exact','watch-gaps','safe-diff-send','ccd-near','ccd-far','unguarded-old',
        'fsr-spin','fg-blur-off','fg-hud-off','fsr1080-bias','rt','rt-lite','fidelity-extra',
        'fg-debug-pacing','cpu-b13-off','cpu-b13','cpu-b13-settle','rebar','heap-set-partial',
        'upload-pool','guards-off','rt-textures-old','rt-lite-b13','rt-b13','b13-tex-old','b13-defaults-off','b13-tex-new',
        'rt-lite-rays-off','rt-lite-water-off','port-constants',
        'guard-batch-off','tex-turns','guard-spin','prelude-away','sweep-bounded','cpu-a-all',
        'b14-bcpack-old','b14-bcpack-nosimd','b14-tex-evict','b14-tex-blocks','b14-tex-holes','b14-tex-tight','b14-tex-backlog','b14-tex-small',
        'split','split-rtlite','queue-post','split-post','split-all',
        'b14-tex-allkinds','b14-unordered-off','b14-pinflips-off','b14-spans-off','split-all-rtlite','b14-cpu-off',
        'rt-lite-b15','rt-lite-geometry','rt-lite-b14rt','rt-lite-glass','rt-lite-faults','rt-lite-exact',
        'map-once','readback-pool-ab','copy-beside',
        'pipe-nowait','pipe-nowait-100','fsr-auto','fsr-newest','fsr-cadence-raw','pipe-wait','fsr-3','pipe-nowait-all',
        'tex-bias','tex-sharp','tex-aniso','tex-cold','held-ab','held-copy-off','rt-lite-b16','rtoff-skip','pace-free','fg-bars','hang-safe','packed-off','sections64','map-aside','mem-d','b16-tex',
        'compact','stencil','ldsneg','e-off','copyfit-off','askgap512','refresh-adaptive','detile-bands','texture-extras','mesh-link','rt-lite-bound','map-aside-split','split-6core-off','mem-peel','batch-trust','batch-trust-fenced','rt-lite-ambcap','mesh-old','guardrest-ab','guardrest500','askfirst','askfirst-ab','offline','composer','fssm','loopguard-off',
        'shader-legacy','brdf-old','uav-order-off','tex-off','b16-best','b16-normal','fg-nosnap','fg-min28','b17-tex','b17-light','b17-best','b18-cpu','b18-tex','b18-bar','b18b','b18c','b18d','b18e','b18f','b18g','b18h','b18i','b18j','b18k','b18l','b18m','b18n','b17-off','b18-off','lod-full','b19a','b19b','b19c','b19d','b19e','b20a','b20b','b20c','b20d','b20e','b20f','b20h','b20i','b21a','b21b','b21c','b21d','b21e','b21f','b21g','b21h','b21i','b21j','b21k','b21l','b21m','b22a','b22b','b22c','b22d','b22e','b22f','b22g','b22h')][string]$Experiment='none')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
# A start that fails must say why and stay readable. The AMD launcher opens this script in a console
# of its own, which closed at once on any error ("a window opens and closes"): with
# VICTORY_PAUSE_ON_FAILURE=1 (the launcher sets it; the .cmd files pause themselves) the window waits
# for Enter. Every failed start also leaves last-start.json beside the logs, without paths or names.
# (VICTORY_LAST_START_DIR: where, for a start that fails before it has a log folder; the tests use it.)
$pauseOnFailure = $env:VICTORY_PAUSE_ON_FAILURE -eq '1'
# The player's own choice of the small-card profile is the one switch kept from the caller (below).
$smallCardAsked = $env:VICTORY_SMALL_CARD
$startState = @{ Stage = 'before the runtime started'; Log = $null; ExitCode = $null; LogDirectory = $(if ($LogDirectory) { $LogDirectory } elseif ($env:VICTORY_LAST_START_DIR) { $env:VICTORY_LAST_START_DIR } else { $null }) }
# What an exit code of the runtime says, in the player's words.
function Get-StartFailureReason([long]$Code) {
    $u = [uint32]($Code -band 0xFFFFFFFFL)
    switch ($u) {
        0xC000001D { return 'This processor does not have an instruction this build uses (AVX2, BMI2 or FMA). Use the generic build of VIctory Bogdy AMD; a processor without AVX2 cannot run the title at all.' }
        0xC0000135 { return 'A DLL is missing: install Microsoft Visual C++ 2015-2022 Redistributable (x64) and try again.' }
        0xC0000139 { return 'A system DLL is too old: update Windows and the graphics driver.' }
        0xC06D007E { return 'Direct3D 12 could not be loaded (d3d12.dll): update Windows and the graphics driver.' }
        0x887A0005 { return 'The graphics card failed or ran out of memory. On a card with 8 GB or less choose the Series S picture, AMD FSR at performance, frame generation off, and close other programs; update the graphics driver.' }
        0xC0000017 { return 'Windows ran out of memory: close other programs or enlarge the page file (16 GB of RAM is the least that works).' }
        0xC000012D { return 'Windows ran out of memory: close other programs or enlarge the page file (16 GB of RAM is the least that works).' }
        0xC0000005 { return 'The runtime crashed (an access violation; often the graphics driver): update the driver; the log says where.' }
        0xC0000409 { return 'The runtime stopped itself after an internal error; the log says which.' }
        3 { return 'This PC''s Direct3D 12 cannot run the translated shaders: Shader Model 6.6 is needed (Windows 11, or Windows 10 with the newer Direct3D 12 the launcher fetches, and a current graphics driver; cards before Radeon RX 400 / GeForce GTX 900 do not have it).' }
        2 { return 'The runtime did not accept its start arguments; the log says which.' }
        default { return 'The runtime reported an error; its last lines are below and in the log.' }
    }
}
# Processor features a znver2 build needs for certain and this processor lacks (PowerShell 7 asks .NET).
function Get-MissingCpuFeatures {
    $missing = @()
    foreach ($name in 'Avx2','Bmi1','Bmi2','Fma','Lzcnt','Popcnt') {
        try {
            $type = [Type]::GetType("System.Runtime.Intrinsics.X86.$name")
            if ($type -and !$type.GetProperty('IsSupported').GetValue($null)) { $missing += $name.ToUpperInvariant() }
        } catch { }
    }
    return ,$missing
}
function Write-StartFailure($ErrorRecord) {
    $code = $startState.ExitCode
    $said = [string]$ErrorRecord.Exception.Message
    $reason = $(if ($null -ne $code) { Get-StartFailureReason $code } else { $said })
    Write-Host ''
    Write-Host '=== VIctory Bogdy AMD did not start or stopped with an error ===' -ForegroundColor Red
    Write-Host ("Stage: " + $startState.Stage)
    Write-Host ("Reason: " + $reason) -ForegroundColor Yellow
    if ($null -ne $code) { Write-Host $said }
    $log = $startState.Log
    if ($log -and (Test-Path -LiteralPath $log -PathType Leaf)) {
        # The runtime's own last words (with the launcher they are only in the files).
        $tail = @()
        foreach ($file in @($log, ($log + '.stdout.log'))) {
            if (Test-Path -LiteralPath $file -PathType Leaf) {
                try { $tail += @(Get-Content -LiteralPath $file -Tail 400 -ErrorAction Stop | Where-Object { $_ -match '^Error:|ERROR|panicked|VIctory:|host GPU failure|this CPU|cannot run' } | Select-Object -Last 6) } catch { }
            }
        }
        if ($tail.Count) { Write-Host 'The runtime said:'; foreach ($line in $tail) { Write-Host ('  ' + $line) } }
        Write-Host "Private log: $log"
    }
    try {
        $directory = $startState.LogDirectory
        if (!$directory) { $directory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy/amd-preload-v1/logs' }
        New-Item -ItemType Directory -Path $directory -Force | Out-Null
        # No paths and no names: a script error may quote a folder, so only its first sentence without paths is kept.
        $plain = ($said -replace '[A-Za-z]:\\[^\s''"]+','<path>')
        [ordered]@{
            EndedUtc = [DateTime]::UtcNow.ToString('o'); Ok = $false; Stage = $startState.Stage
            ExitCode = $code
            ExitCodeHex = $(if ($null -ne $code) { '0x' + ([uint32]($code -band 0xFFFFFFFFL)).ToString('X8') } else { $null })
            Reason = $(if ($null -ne $code) { $reason } else { $plain })
            LogFile = $(if ($log) { Split-Path $log -Leaf } else { $null })
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $directory 'last-start.json') -Encoding utf8
    } catch { }
    if ($pauseOnFailure) {
        try { $null = Read-Host 'Press Enter to close this window' } catch { }
    }
}
trap { Write-StartFailure $_; break }
# Named comparison sets; nothing else from the caller's environment reaches the runtime.
# The portable profile keeps a value set here instead of its own.
# Beta.16 defaults (the operator's preferred best-of set): applied unless the chosen set names the switch.
# VICTORY_BVH_SKIP only without the structure builder (ray tracing sets); the runtime also ignores it there.
# VICTORY_LOOP_GUARD is in the shader cache key, so the preparation receives the same values (PREPARE_AMD.ps1).
function Get-DefaultSwitches([System.Collections.IDictionary]$Chosen) {
    $defaults = [ordered]@{ VICTORY_BVH_SKIP = '1'; VICTORY_ASK_FIRST = '1'; VICTORY_BATCH_TRUST = '1'; VICTORY_BATCH_EXACT = '1'; VICTORY_GUARD_REST = '500'; VICTORY_LOOP_GUARD = '0' }
    $out = [ordered]@{}
    foreach ($key in $defaults.Keys) {
        if ($Chosen.Contains($key)) { continue }
        if ($key -eq 'VICTORY_BVH_SKIP' -and ($Chosen.Contains('VICTORY_BVH_BUILDER') -or $Chosen.Contains('VICTORY_RT_NATIVE'))) { continue }
        $out[$key] = $defaults[$key]
    }
    return $out
}
function Get-RunSwitches([string]$Name) {
    $chosen = Get-ExperimentSwitches $Name
    $run = Get-DefaultSwitches $chosen
    foreach ($key in $chosen.Keys) { $run[$key] = $chosen[$key] }
    # Beta.18 defaults (the operator's played 'b18m'), with the ray tracing sets too: 'rt-lite' was played with them.
    # Not in the beta.16 sets, the beta.17 and beta.18 comparison sets (each names all its own), or the ambient sets.
    if ($Name -notin @('b16-best','b16-normal') -and $Name -notlike 'b17-*' -and $Name -notlike 'b18*' -and
        !@($chosen.Keys | Where-Object { $_ -like 'VICTORY_AMBIENT*' }).Count) {
        $best = Get-ExperimentSwitches 'b18m'
        foreach ($key in $best.Keys) { if (!$chosen.Contains($key)) { $run[$key] = $best[$key] } }
        # Beta.19 defaults (the operator's played 'b19d': the graphics heap's twin, less CPU, textures looked at later).
        # The beta.19 comparison sets name their own pieces; 'b18m' is beta.18 whole.
        # Not with ray tracing: textures flickered there (rt-lite, 2026-12-03), so it stays with the beta.18 values.
        if ($Name -notlike 'b19*' -and !$chosen.Contains('VICTORY_RT_NATIVE')) {
            $best = Get-ExperimentSwitches 'b19d'
            foreach ($key in $best.Keys) { if (!$chosen.Contains($key)) { $run[$key] = $best[$key] } }
        }
        # Beta.20 defaults (the operator's played 'b20i': no black textures in front, the heap twin's write watch asked
        # once per run, decoder history kept, 16 ms a frame for the texture passes). The beta.20 sets name their own.
        if ($Name -notlike 'b19*' -and $Name -notlike 'b20*' -and !$chosen.Contains('VICTORY_RT_NATIVE')) {
            $best = Get-ExperimentSwitches 'b20i'
            foreach ($key in $best.Keys) { if (!$chosen.Contains($key)) { $run[$key] = $best[$key] } }
        }
        # Beta.21 defaults (the operator's played 'b21m': direct copy-back, DirectStorage wake-one/oldest/decoded cache,
        # audio async, write-watch asking cuts, safe diff send, 4 KiB own-write notes, 24 ms a frame for the texture
        # passes, mouse camera). The beta.20 and beta.21 sets name their own.
        if ($Name -notlike 'b19*' -and $Name -notlike 'b20*' -and $Name -notlike 'b21*' -and !$chosen.Contains('VICTORY_RT_NATIVE')) {
            $best = Get-ExperimentSwitches 'b21m'
            foreach ($key in $best.Keys) { if (!$chosen.Contains($key)) { $run[$key] = $best[$key] } }
        }
        # Beta.22 defaults (the operator's played 'b22h': the title's detail distance really set, 1 instead of the
        # b18m 0.5 that never reached it; small far objects culled; far cars simpler; grass without shadows; texture,
        # tree and far-tree levels 2). The beta.22 sets name their own.
        if ($Name -notlike 'b19*' -and $Name -notlike 'b20*' -and $Name -notlike 'b21*' -and $Name -notlike 'b22*' -and
            !$chosen.Contains('VICTORY_RT_NATIVE')) {
            $best = Get-ExperimentSwitches 'b22h'
            foreach ($key in $best.Keys) { if (!$chosen.Contains($key)) { $run[$key] = $best[$key] } }
        }
    }
    return $run
}
function Get-ExperimentSwitches([string]$Name) {
    switch ($Name) {
        'ro-off' { return [ordered]@{ VICTORY_GPU_RO_SKIP = '0' } }
        'beta10-extra' { return [ordered]@{ VICTORY_MERGE_STRIPES = '1'; VICTORY_BURY_THREAD = '1'; VICTORY_TITLE_AFFINITY = 'ignore' } }
        'fault-ask-old' { return [ordered]@{ VICTORY_FAULT_ASK = '1' } }
        'stale-old' { return [ordered]@{ VICTORY_STALE_TEXTURES = 'start' } }
        'textures-extra' { return [ordered]@{ VICTORY_SMALL_WHEN_FULL = '1'; VICTORY_TEXTURE_PRIORITY = '1'; VICTORY_RECHECK_LAST = '1'; VICTORY_KEPT_SWEEP = '120' } }
        'sky-sharp' { return [ordered]@{ VICTORY_EARLY_NOT = 'all'; VICTORY_UPSCALE_LOD_BIAS = '-0.4' } }
        'stale-off' { return [ordered]@{ VICTORY_STALE_TEXTURES = '0' } }
        'sky-log' { return [ordered]@{ VICTORY_SKY_SAMPLERS = '1' } }
        'force-linear' { return [ordered]@{ VICTORY_FORCE_LINEAR = '1' } }
        'listed-batch' { return [ordered]@{ VICTORY_LISTED_BATCH = '1' } }
        'fewer-threads' { return [ordered]@{ VICTORY_THIN_THREADS = '6'; VICTORY_PIPELINE_WORKERS = '4'; VICTORY_DSTORAGE_WORKERS = '6' } }
        'beta8-defaults' { return [ordered]@{ VICTORY_CARD_AWAKE = '1'; VICTORY_PLACED_ORDER = '0'; VICTORY_FAULT_UNLOCKED = '0'; VICTORY_PASSES_HOT = '0'; VICTORY_TEXSPK_PASS_MS = '0' } }
        # beta12: frame pacing and caps.
        'cutscene-24' { return [ordered]@{ VICTORY_FPS_CAP = '24' } }
        'cap-20' { return [ordered]@{ VICTORY_FPS_CAP = '20' } }
        'cap-30' { return [ordered]@{ VICTORY_FPS_CAP = '30' } }
        'latency-2' { return [ordered]@{ VICTORY_FRAME_LATENCY = '2' } }
        # beta12: the earlier behaviour of a default changed in this version, or an opt-in check.
        'room-real' { return [ordered]@{ VICTORY_ROOM_REAL = '1' } }
        'early-list-old' { return [ordered]@{ VICTORY_EARLY_LIST = '1' } }
        'rdna4-cull-keep' { return [ordered]@{ VICTORY_RDNA4_CULL_SKIP = '0' } }
        'plane-pin-old' { return [ordered]@{ VICTORY_PLANE_PIN = '1' } }
        'head-map-old' { return [ordered]@{ VICTORY_HEAD_MAP_EARLY = '0' } }
        # beta12: worker pools and CPU placement.
        'pool-pipelines4' { return [ordered]@{ VICTORY_PIPELINE_WORKERS = '4' } }
        'pool-thin4' { return [ordered]@{ VICTORY_THIN_THREADS = '4' } }
        'pool-under3' { return [ordered]@{ VICTORY_UNDER_THREADS = '3' } }
        'pool-land2' { return [ordered]@{ VICTORY_LAND_THREADS = '2' } }
        'cpu-exact' { return [ordered]@{ VICTORY_PLAN_LEAN = '1'; VICTORY_XMA_FAST = '1'; VICTORY_OPEN_WAIT_FAST = '1' } }
        'watch-gaps' { return [ordered]@{ VICTORY_GAPS_ONE_ASK = '1' } }
        'safe-diff-send' { return [ordered]@{ VICTORY_SAFE_DIFF_SEND = '1' } }
        'ccd-near' { return [ordered]@{ VICTORY_CCD_PLACE = 'near' } }
        'ccd-far' { return [ordered]@{ VICTORY_CCD_PLACE = 'far' } }
        'unguarded-old' { return [ordered]@{ VICTORY_UNGUARDED_VIEW_SKIP = '0' } }
        # beta12: AMD FSR and frame generation.
        'fsr-spin' { return [ordered]@{ VICTORY_FSR_PACING = 'spin' } }
        'fg-blur-off' { return [ordered]@{ VICTORY_FG_BLUR_RESET = '0' } }
        'fg-hud-off' { return [ordered]@{ VICTORY_FRAMEGEN_HUDLESS = '0' } }
        'fsr1080-bias' { return [ordered]@{ VICTORY_UPSCALE_LOD_BIAS = '-0.4' } }
        # Ray tracing (BackseatDrivers-Unbound/VIctory-AMD-RT 9492b0dc, opt-in): the full recipe, a lighter
        # one with the held-pages cap for 16 GB cards, and the opt-in texture fidelity switches.
        'rt' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_REHYDRATE_INPUTS = '1'; VICTORY_RT_INPUTS = '1'; VICTORY_BVH_AHEAD = '1'; VICTORY_SEAM_LOADS = '1'; VICTORY_D3D12_DRED = '0'; VICTORY_EARLY_DEPTH = '0' } }
        'rt-lite' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0' } }
        'fidelity-extra' { return [ordered]@{ VICTORY_COMPUTE_LOD = '1'; VICTORY_CUBE_ARRAYS = '1' } }
        'fg-debug-pacing' { return [ordered]@{ VICTORY_FSR_FRAMEGEN_DEBUG = '1' } }
        'cpu-b13-off' { return [ordered]@{ VICTORY_REFUSED_KEEP = '0'; VICTORY_PRESENT_ALONE = '0' } }
        'cpu-b13' { return [ordered]@{ VICTORY_PLACED_THROUGH = '1'; VICTORY_SCOPED_WRITES = '1'; VICTORY_TITLE_SUBMIT_MERGE = '1'; VICTORY_WAIT_SPIN = '500' } }
        'cpu-b13-settle' { return [ordered]@{ VICTORY_PLACED_THROUGH = '1'; VICTORY_SCOPED_WRITES = '1'; VICTORY_TITLE_SUBMIT_MERGE = '1'; VICTORY_WAIT_SPIN = '500'; VICTORY_SETTLE_UNLOCKED = '1' } }
        'rebar' { return [ordered]@{ VICTORY_REBAR_STAGING = '1' } }
        'heap-set-partial' { return [ordered]@{ VICTORY_WAIT_SPIN = '500'; VICTORY_SETTLE_UNLOCKED = '1'; VICTORY_FILL_TITLE = '1' } }
        # beta13: upload buffers placed in pooled upload blocks (opt-in), and the new safety defaults off.
        # beta13 bisection: the new texture-room defaults (and the old warm-bad list) off; then every new default off.
        'b13-tex-old' { return [ordered]@{ VICTORY_PC_HOLES = '0'; VICTORY_POOL_TIGHT_FIT = '0'; VICTORY_RESTING_NOT_ROOM = '0'; VICTORY_COMMIT_GROWTH = '0'; VICTORY_WARM_BAD = '0' } }
        # beta14: ray tracing A/Bs from Project-VC (RX 9070 XT: ACTIVATE_RAYS=0 78.5-83.8 -> 64.7 ms; picture not judged) and the
        # contested renderer port constants (VIctory-NVIDIA #3859 vs cool_fox 42b4af3f / eikkapine: settle on this PC).
        'rt-lite-rays-off' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_ACTIVATE_RAYS = '0' } }
        'rt-lite-water-off' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_WATER_LIGHT = '0' } }
        # beta14 team A: GUARD_BATCH is on (foxhound dd8c48ab); the rest opt-in (foxhound #83, VIctory-NVIDIA #3523, foxhound #89, #3858).
        'guard-batch-off' { return [ordered]@{ VICTORY_GUARD_BATCH = '0' } }
        'tex-turns' { return [ordered]@{ VICTORY_TEXTURE_TURN_MAX = '64' } }
        'guard-spin' { return [ordered]@{ VICTORY_GUARD_SPIN = '50' } }
        'prelude-away' { return [ordered]@{ VICTORY_PRELUDE_AWAY = '1' } }
        'sweep-bounded' { return [ordered]@{ VICTORY_SWEEP_BOUNDED = '1'; VICTORY_SWEEP_SPREAD = '1' } }
        'cpu-a-all' { return [ordered]@{ VICTORY_TEXTURE_TURN_MAX = '64'; VICTORY_GUARD_SPIN = '50'; VICTORY_PRELUDE_AWAY = '1'; VICTORY_SWEEP_BOUNDED = '1'; VICTORY_SWEEP_SPREAD = '1' } }
        # beta14 team C: the faster BCPack decoder is on (elaboratecl 88b714c2, Zen 2 safe); the reworked texture-room switches opt-in.
        'b14-bcpack-old' { return [ordered]@{ VICTORY_BCPACK_OLD = '1' } }
        'b14-bcpack-nosimd' { return [ordered]@{ VICTORY_BCPACK_SIMD = '0' } }
        'b14-tex-evict' { return [ordered]@{ VICTORY_RESTING_NOT_ROOM = '1' } }
        'b14-tex-blocks' { return [ordered]@{ VICTORY_ROOM_BY_BLOCKS = '1' } }
        'b14-tex-holes' { return [ordered]@{ VICTORY_PC_HOLES = '1' } }
        'b14-tex-tight' { return [ordered]@{ VICTORY_POOL_TIGHT_FIT = '1' } }
        'b14-tex-backlog' { return [ordered]@{ VICTORY_TEXSPK_PASS_MS = '8'; VICTORY_TEXSPK_BACKLOG = '1' } }
        'b14-tex-small' { return [ordered]@{ VICTORY_SMALL_WHEN_FULL = '1' } }
        # beta14 team B: submissions sent by a thread of their own (foxhound 662ed959 = VIctory-NVIDIA #1418, #3881 fix) and posted
        # texture-queue notes (#3476). Never with SETTLE_UNLOCKED (VIctory-NVIDIA #3103 not ported).
        'split' { return [ordered]@{ VICTORY_SUBMIT_SPLIT = '1'; VICTORY_RELAY_COPY = '1' } }
        'split-rtlite' { return [ordered]@{ VICTORY_SUBMIT_SPLIT = '1'; VICTORY_RELAY_COPY = '1'; VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0' } }
        'queue-post' { return [ordered]@{ VICTORY_QUEUE_POST = '1' } }
        'split-post' { return [ordered]@{ VICTORY_SUBMIT_SPLIT = '1'; VICTORY_RELAY_COPY = '1'; VICTORY_QUEUE_POST = '1' } }
        'split-all' { return [ordered]@{ VICTORY_SUBMIT_SPLIT = '1'; VICTORY_RELAY_COPY = '1'; VICTORY_QUEUE_POST = '1'; VICTORY_TEXTURE_TURN_MAX = '64'; VICTORY_PRELUDE_AWAY = '1'; VICTORY_GUARD_SPIN = '50' } }
        # beta14 team C part 2: on by default UNORDERED_NOW_KB (foxhound 39e33eb0), SPANS_QUICK (#3514), PIN_FLIPS (#3840); opt-in #3780.
        # beta14 defaults (split-all minus TEXTURE_TURN_MAX) off together: beta13's CPU path.
        # beta15 ray tracing (FiveNine/victory-proton ae1624b6, f7ace5b8, 86986048; VIctory-NVIDIA issue #2109). The builder barrier is on with RT.
        'rt-lite-b15' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_BVH_FAULTS_ALL = '16384'; VICTORY_EARLY_DEPTH = '0' } }
        'rt-lite-geometry' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_BVH_FAULTS_ALL = '16384'; VICTORY_EARLY_DEPTH = '0'; VICTORY_BVH_GEOMETRY = '1'; VICTORY_BVH_RECLAIM_COLD = '1' } }
        'rt-lite-b14rt' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_BVH_BARRIER = '0' } }
        'rt-lite-glass' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_EARLY_DEPTH = '0' } }
        'rt-lite-faults' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_BVH_FAULTS_ALL = '16384' } }
        'rt-lite-exact' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0' } }
        # beta15 team D: READBACK_POOL (foxhound #116) and COPY_OPEN_UNLOCKED (VIctory-NVIDIA #4027) are on; MAP_ONCE (#3850) opt-in.
        # beta15 team A: pipeline waits cut once the driver compiles (VIctory-NVIDIA #2580, opt-in) and the FSR swap chain provider (GPUOpen FSR SDK 2.4).
        # beta15 team B: translator fixes on by default (VIctory-NVIDIA #3844, #3894, #2462, #2421, #2479, #2487); A/Bs (each changes the shader cache key).
        'shader-legacy' { return [ordered]@{ VICTORY_LOOP_TRIPS = '0'; VICTORY_VMEM_ALIGN4 = '0'; VICTORY_CLASS_BITWISE = '0'; VICTORY_UAV_ORDER = '0'; VICTORY_MESH_STRIDE_XYZ = '0'; VICTORY_SCC_CARRY = '0' } }
        'brdf-old' { return [ordered]@{ VICTORY_LOOP_TRIPS = '0' } }
        'uav-order-off' { return [ordered]@{ VICTORY_UAV_ORDER = '0' } }
        'pipe-nowait' { return [ordered]@{ VICTORY_PIPELINE_WAIT_COMPILES = '0' } }
        'pipe-nowait-100' { return [ordered]@{ VICTORY_PIPELINE_WAIT_COMPILES = '0'; VICTORY_PIPELINE_COMPILE_GRACE_MS = '100' } }
        'fsr-auto' { return [ordered]@{ VICTORY_FSR_PROVIDER = 'auto' } }
        # beta15 FINAL defaults: FidelityFX picks the swap chain provider and pipeline waits end at the compile; these restore beta15A.
        'pipe-wait' { return [ordered]@{ VICTORY_PIPELINE_WAIT_COMPILES = '1' } }
        'fsr-3' { return [ordered]@{ VICTORY_FSR_PROVIDER = '3' } }
        'pipe-nowait-all' { return [ordered]@{ VICTORY_PIPELINE_CUT_DISPATCHES = '1' } }
        # beta16 A/B sets (teams A-D)
        'tex-bias' { return [ordered]@{ VICTORY_FSR_MIP_BIAS = '-0.5'; VICTORY_ANISOTROPY = '16' } }
        'tex-sharp' { return [ordered]@{ VICTORY_FSR_SHARPNESS = '0.4'; VICTORY_ANISOTROPY = '16' } }
        'tex-aniso' { return [ordered]@{ VICTORY_ANISOTROPY = '16' } }
        'b16-tex' { return [ordered]@{ VICTORY_FSR_MIP_BIAS = '-0.5'; VICTORY_FSR_SHARPNESS = '0.4'; VICTORY_ANISOTROPY = '16' } }
        # beta16B: the texture set is the default; these restore the title's, the best CPU set and FG A/Bs.
        'tex-off' { return [ordered]@{ VICTORY_FSR_MIP_BIAS = '0'; VICTORY_FSR_SHARPNESS = 'title'; VICTORY_ANISOTROPY = 'title' } }
        # beta16 final: these are the defaults (Get-DefaultSwitches), so 'b16-best' changes nothing;
        # 'b16-normal' returns to the earlier defaults.
        # beta17: texture memory experiment (title told less of its memory used).
        'b17-tex' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048' } }
        # beta17: ReVIctory 925ac0a32f RT stand-ins with ReVIctory's own defaults.
        'b17-light' { return [ordered]@{ VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1' } }
        # Both of the above together (textures + indirect light stand-ins).
        'b17-best' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1' } }
        # Without the beta.18 defaults (the beta.16 ones stay); b17-off is the same start under its older name.
        'b17-off' { return [ordered]@{ VICTORY_TITLE_USED_MB = '0' } }
        'b18-off' { return [ordered]@{ VICTORY_TITLE_USED_MB = '0' } }
        # Beta.19 tests over the beta.18 defaults: slots whose memory stays away looked at ever more seldom (b19a),
        # and more time for a frame's texture passes as well (b19b).
        'b19a' { return [ordered]@{ VICTORY_TEXTURE_LOOK_BACKOFF = '1' } }
        'b19b' { return [ordered]@{ VICTORY_TEXTURE_LOOK_BACKOFF = '1'; VICTORY_TEXSPK_PASS_MS = '14' } }
        # The ported pieces, each set over the one before: less CPU and fewer idle lists (b19c), the graphics heap's twin
        # in the card's memory (b19d), constant buffers read there (b19e).
        'b19c' { return [ordered]@{ VICTORY_TEXTURE_LOOK_BACKOFF = '1'; VICTORY_INDEX_HEAP_SPANS = '1'; VICTORY_LAZY_BACKS = '1'; VICTORY_LIST_POOL_MOST = '192' } }
        'b19d' { return [ordered]@{ VICTORY_TEXTURE_LOOK_BACKOFF = '1'; VICTORY_INDEX_HEAP_SPANS = '1'; VICTORY_LAZY_BACKS = '1'; VICTORY_LIST_POOL_MOST = '192'; VICTORY_HEAP_TWIN = '1' } }
        # Beta.20 tests over the beta.19 defaults, from Darner: full GPU waits with nothing written since the last one
        # left out (b20a); and the heap twin's write watch asked once per run, decoder history kept per thread (b20b).
        'b20a' { return [ordered]@{ VICTORY_QUIET_WAITS = '1' } }
        # Without the quiet waits (b20a/b20b showed a grey screen while loading, 2026-12-03): the other two pieces alone.
        'b20c' { return [ordered]@{ VICTORY_TWIN_JOIN = '1'; VICTORY_BC_HISTORY_REUSE = '1' } }
        # b20c plus MiniVI's pieces: the title's priority boost kept and its present let go two submissions early (b20d);
        # and first texture uploads in the lists, not a copy queue of their own (b20e, RDNA-proton-line 48626ef6).
        'b20d' { return [ordered]@{ VICTORY_TWIN_JOIN = '1'; VICTORY_BC_HISTORY_REUSE = '1'; VICTORY_TITLE_BOOST = '1'; VICTORY_PRESENT_RELEASE = '2' } }
        'b20e' { return [ordered]@{ VICTORY_TWIN_JOIN = '1'; VICTORY_BC_HISTORY_REUSE = '1'; VICTORY_TITLE_BOOST = '1'; VICTORY_PRESENT_RELEASE = '2'; VICTORY_UPLOAD_AHEAD = '0' } }
        # b20d with six list translators instead of eight, as 0Arbor0/Arbor-mix's measured profile (b20f).
        'b20f' { return [ordered]@{ VICTORY_TWIN_JOIN = '1'; VICTORY_BC_HISTORY_REUSE = '1'; VICTORY_TITLE_BOOST = '1'; VICTORY_PRESENT_RELEASE = '2'; VICTORY_THIN_THREADS = '6' } }
        # b20e with the title's streaming workers at normal priority instead of below normal (b20h): textures the
        # title streams came late in front (2026-12-03 logs: thousands below their top level by its own views).
        'b20h' { return [ordered]@{ VICTORY_TWIN_JOIN = '1'; VICTORY_BC_HISTORY_REUSE = '1'; VICTORY_TITLE_BOOST = '1'; VICTORY_PRESENT_RELEASE = '2'; VICTORY_UPLOAD_AHEAD = '0'; VICTORY_DSTORAGE_PRIORITY = '0' } }
        # b20c (the user's best textures) with 16 ms a frame for the texture passes instead of 8 (b20i): textures came in
        # late in front in beta.19 too.
        'b20i' { return [ordered]@{ VICTORY_TWIN_JOIN = '1'; VICTORY_BC_HISTORY_REUSE = '1'; VICTORY_TEXSPK_PASS_MS = '16' } }
        # beta21 A/B: same beta20 baseline; B shows the first complete level of partly mapped textures.
        'b21a' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1' } }
        'b21b' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1' } }
        # The same executable and picture as b21b, with 24 ms instead of 16 for a frame's
        # combined texture passes. Isolate whether first-look backlog clears sooner or hurts FPS.
        'b21c' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24' } }
        # D with a one-level FSR sampling bias to test remaining blur; the runtime
        # refuses levels that the title's view does not expose. Visual/FPS trial only.
        'b21d' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_FSR_MIP_BIAS = '-1' } }
        # D plus title windows in CPU-mapped card memory (Resizable BAR; VIctory-lap 8e3293c6 measured 1024 MB on a 12 GB card).
        'b21e' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_WINDOWS_BAR_MB = '1024' } }
        # D's set plus every beta21 G port (no BAR windows: F's 1 GB took texture room, 187 vs 20 no-room lines): audio off the title's threads (ReVIctory 71de60b2/04d9ff39), one-at-a-time helpers raised (own), DirectStorage write guard, anti-flicker culling guards (ReVIctory cac3d3c7), copy filter (own).
        'b21f' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_HELPER_PRIORITY_ONES = '1'; VICTORY_COMING_WAITS = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_PLACED_BY_VIEW = '1'; VICTORY_SNAPSHOT_UAV_TABLES = '1'; VICTORY_COPY_FILTER = '1' } }
        # G without the two CPU suspects of the first G run (copies +3 ms/frame): no COPY_FILTER, no SNAPSHOT_UAV_TABLES.
        'b21g' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_HELPER_PRIORITY_ONES = '1'; VICTORY_COMING_WAITS = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_PLACED_BY_VIEW = '1' } }
        # G2 without HELPER_PRIORITY_ONES: it lowers the copy pool (shadow::wide) to normal; G2 copies were ~4 ms/frame above beta20 I.
        'b21h' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_COMING_WAITS = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_PLACED_BY_VIEW = '1' } }
        # beta21 I: D's texture fixes + tuned audio + readback ahead of the relay + DirectStorage wake-one/oldest/decoded cache (no COMING_WAITS, no PLACED_BY_VIEW: WHY-SLOWER.md).
        'b21i' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_READBACK_DIRECT = '1'; VICTORY_DSTORAGE_WAKE_ONE = '1'; VICTORY_DSTORAGE_ORDER = 'oldest'; VICTORY_DSTORAGE_DECODED_CACHE = '1' } }
        # beta21 J: I plus 4 KiB guard pages (own code, idea from foxhound #532).
        'b21j' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_READBACK_DIRECT = '1'; VICTORY_DSTORAGE_WAKE_ONE = '1'; VICTORY_DSTORAGE_ORDER = 'oldest'; VICTORY_DSTORAGE_DECODED_CACHE = '1'; VICTORY_GUARD_PAGES = '1' } }
        # beta21 K: I plus content-compared sends to card copies (existing SAFE_DIFF_SEND) and 4 KiB notes of our own writes (GUARD2.md).
        'b21k' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_READBACK_DIRECT = '1'; VICTORY_DSTORAGE_WAKE_ONE = '1'; VICTORY_DSTORAGE_ORDER = 'oldest'; VICTORY_DSTORAGE_DECODED_CACHE = '1'; VICTORY_SAFE_DIFF_SEND = '1'; VICTORY_NOTE_PARTS = '1' } }
        # beta21 L: I plus write-watch asking cuts (ASK.md): hold only asked runs, lock-free nothing_new mirror, heap twin ahead no sooner than 6 ms.
        'b21l' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_READBACK_DIRECT = '1'; VICTORY_DSTORAGE_WAKE_ONE = '1'; VICTORY_DSTORAGE_ORDER = 'oldest'; VICTORY_DSTORAGE_DECODED_CACHE = '1'; VICTORY_ASK_HOLD_RUNS = '1'; VICTORY_JOURNAL_MIRROR = '1'; VICTORY_TWIN_AHEAD_MS = '6' } }
        # beta21 M: L plus K's content-compared sends and 4 KiB own-write notes.
        'b21m' { return [ordered]@{ VICTORY_MOUSE_CAPTURE = '1'; VICTORY_MOUSE_WARP = '1'; VICTORY_PARTLY_CLAMP = '1'; VICTORY_TEXSPK_PASS_MS = '24'; VICTORY_APU_ASYNC = '1'; VICTORY_DSP_ASYNC = '1'; VICTORY_OCCLUSION_FAR = '1'; VICTORY_READBACK_DIRECT = '1'; VICTORY_DSTORAGE_WAKE_ONE = '1'; VICTORY_DSTORAGE_ORDER = 'oldest'; VICTORY_DSTORAGE_DECODED_CACHE = '1'; VICTORY_ASK_HOLD_RUNS = '1'; VICTORY_JOURNAL_MIRROR = '1'; VICTORY_TWIN_AHEAD_MS = '6'; VICTORY_SAFE_DIFF_SEND = '1'; VICTORY_NOTE_PARTS = '1' } }
        # beta22 test sets, each on top of the beta.21 defaults ('b21m'), one change at a time:
        # A: the title is told it uses at most 1024 MiB (2048 in the defaults), so its own streaming may keep higher mips.
        'b22a' { return [ordered]@{ VICTORY_TITLE_USED_MB = '1024' } }
        # B: more texture pass time a frame (24 -> 32 ms) and three times that in a backlog: fewer late/black textures.
        'b22b' { return [ordered]@{ VICTORY_TEXSPK_PASS_MS = '32'; VICTORY_TEXSPK_BACKLOG = '1' } }
        # C: the title's threads capped at above normal, so they no longer pre-empt our translators (CPU / FPS).
        'b22c' { return [ordered]@{ VICTORY_TITLE_PRIORITY_MOST = 'above-normal' } }
        # D: A and B together.
        'b22d' { return [ordered]@{ VICTORY_TITLE_USED_MB = '1024'; VICTORY_TEXSPK_PASS_MS = '32'; VICTORY_TEXSPK_BACKLOG = '1' } }
        # E: the title's own world detail distance (1, as on the console) instead of the b18m default 0.5:
        # distant trees and buildings; no pipeline changes.
        'b22e' { return [ordered]@{ VICTORY_LOD_SCALE = '1' } }
        # F (7e692277): the detail distance now really moves (0.85: 857 m instead of the title's 1000),
        # small far objects culled (RDNA3 PC_QUALITY 1.35), far cars simpler, grass without shadows,
        # and the title's live quality levels logged (textureQuality) for the next step.
        'b22f' { return [ordered]@{ VICTORY_LOD_SCALE = '0.85'; VICTORY_SMALL_CULL = '1.35'; VICTORY_VEHICLE_LOD_BIAS = '0.5'; VICTORY_GRASS_SHADOWS = '0'; VICTORY_TITLE_SETTINGS_PROBE = '1' } }
        # G: F (measured: more real FPS in every draw band than beta21 final) with the title's texture,
        # tree and far-tree (imposter) levels one step up from what Series S runs (1, 0, 0).
        'b22g' { return [ordered]@{ VICTORY_LOD_SCALE = '0.85'; VICTORY_SMALL_CULL = '1.35'; VICTORY_VEHICLE_LOD_BIAS = '0.5'; VICTORY_GRASS_SHADOWS = '0'; VICTORY_TITLE_SETTINGS_PROBE = '1'; VICTORY_TITLE_QUALITY = 'textureQuality=2,treeQuality=1,imposterQuality=1' } }
        # H: G with the title's full detail distance (1: trees turn from far stand-ins into models
        # further out) and trees and far trees one more step (operator: distant trees still blurry).
        'b22h' { return [ordered]@{ VICTORY_LOD_SCALE = '1'; VICTORY_SMALL_CULL = '1.35'; VICTORY_VEHICLE_LOD_BIAS = '0.5'; VICTORY_GRASS_SHADOWS = '0'; VICTORY_TITLE_SETTINGS_PROBE = '1'; VICTORY_TITLE_QUALITY = 'textureQuality=2,treeQuality=2,imposterQuality=2' } }
        'b20b' { return [ordered]@{ VICTORY_QUIET_WAITS = '1'; VICTORY_TWIN_JOIN = '1'; VICTORY_BC_HISTORY_REUSE = '1' } }
        'b19e' { return [ordered]@{ VICTORY_TEXTURE_LOOK_BACKOFF = '1'; VICTORY_INDEX_HEAP_SPANS = '1'; VICTORY_LAZY_BACKS = '1'; VICTORY_LIST_POOL_MOST = '192'; VICTORY_HEAP_TWIN = '1'; VICTORY_CBV_ALIGN = '1' } }
        # The beta.18 defaults with the title's own world detail distance (they draw less of it: 0.5).
        'lod-full' { return [ordered]@{ VICTORY_LOD_SCALE = '1' } }
        # Beta.18: the b17-best values and, one at a time: waits for new card memory beside each other;
        # textures keep what they showed and get longer passes; windows in card memory the CPU maps (needs Resizable BAR).
        'b18-cpu' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_MAPPED_APART = '1' } }
        'b18-tex' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_KEEP_SHOWN = '2'; VICTORY_TEXTURE_STAGE_MS = '24' } }
        'b18-bar' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_WINDOWS_BAR_MB = '1024' } }
        # Beta.18 rounds B and C: the CPU work, and with it the textures and AMD's ML frame generation.
        'b18b' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1' } }
        'b18e' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18f' { return [ordered]@{ VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18g' { return [ordered]@{ VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18h' { return [ordered]@{ VICTORY_UPLOAD_POOL = '1'; VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18i' { return [ordered]@{ VICTORY_RANGE_MEMO = '1'; VICTORY_SCRATCH_ANY_SIZE = '1'; VICTORY_UPLOAD_POOL = '1'; VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18j' { return [ordered]@{ VICTORY_PLANE_SAME = '1'; VICTORY_RANGE_MEMO = '1'; VICTORY_SCRATCH_ANY_SIZE = '1'; VICTORY_UPLOAD_POOL = '1'; VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18k' { return [ordered]@{ VICTORY_TABLE_SAME = '1'; VICTORY_SHARED_ZEROS = '1'; VICTORY_PLANE_SAME = '1'; VICTORY_RANGE_MEMO = '1'; VICTORY_SCRATCH_ANY_SIZE = '1'; VICTORY_UPLOAD_POOL = '1'; VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18l' { return [ordered]@{ VICTORY_JOIN_PARTS = '16'; VICTORY_SUBMIT_FRAMES = '2'; VICTORY_LANE_CORE = '1'; VICTORY_TABLE_SAME = '1'; VICTORY_SHARED_ZEROS = '1'; VICTORY_PLANE_SAME = '1'; VICTORY_RANGE_MEMO = '1'; VICTORY_SCRATCH_ANY_SIZE = '1'; VICTORY_UPLOAD_POOL = '1'; VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18m' { return [ordered]@{ VICTORY_MIMALLOC = '1'; VICTORY_TEXTURE_LOOK_MS = '350'; VICTORY_GONE_NEUTRAL = '1'; VICTORY_TABLE_SAME = '1'; VICTORY_SHARED_ZEROS = '1'; VICTORY_PLANE_SAME = '1'; VICTORY_RANGE_MEMO = '1'; VICTORY_SCRATCH_ANY_SIZE = '1'; VICTORY_UPLOAD_POOL = '1'; VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18n' { return [ordered]@{ VICTORY_MIMALLOC = '1'; VICTORY_TEXTURE_LOOK_MS = '350'; VICTORY_JOIN_PARTS = '16'; VICTORY_SUBMIT_FRAMES = '2'; VICTORY_LANE_CORE = '1'; VICTORY_GONE_NEUTRAL = '1'; VICTORY_TABLE_SAME = '1'; VICTORY_SHARED_ZEROS = '1'; VICTORY_PLANE_SAME = '1'; VICTORY_RANGE_MEMO = '1'; VICTORY_SCRATCH_ANY_SIZE = '1'; VICTORY_UPLOAD_POOL = '1'; VICTORY_LOD_SCALE = '0.5'; VICTORY_TEXTURE_AGAIN_FRAMES = '15'; VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_AHEAD_SIZES = '1'; VICTORY_BUDGET_PACK = '1' } }
        'b18d' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_FG_ML = '1' } }
        'b18c' { return [ordered]@{ VICTORY_TITLE_USED_MB = '2048'; VICTORY_AMBIENT_RV = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_CAMERA = '1'; VICTORY_AMBIENT_ALPHA = '2'; VICTORY_AMBIENT_LIGHTS = '1'; VICTORY_AMBIENT_SECONDARY = '1'; VICTORY_AMBIENT_LOCAL_GATE = '1'; VICTORY_AMBIENT_SETTLE = '250,3'; VICTORY_REFLECT_STANDIN = '1'; VICTORY_REFLECT_GLASS = '1'; VICTORY_REFLECT_WATER = '1'; VICTORY_REFLECT_RAYMISS = '1'; VICTORY_SIFT_MANY = '1'; VICTORY_MAPPED_APART = '1'; VICTORY_PRESSURE_RELATIVE = '1'; VICTORY_KEEP_COPIED_LEVELS = '1'; VICTORY_KEEP_SHOWN = '2'; VICTORY_TEXTURE_STAGE_MS = '24'; VICTORY_FG_ML = '1' } }
        'b16-best' { return [ordered]@{ VICTORY_BVH_SKIP = '1'; VICTORY_ASK_FIRST = '1'; VICTORY_BATCH_TRUST = '1'; VICTORY_BATCH_EXACT = '1'; VICTORY_GUARD_REST = '500'; VICTORY_LOOP_GUARD = '0' } }
        'b16-normal' { return [ordered]@{ VICTORY_BVH_SKIP = '0'; VICTORY_ASK_FIRST = '0'; VICTORY_BATCH_TRUST = '0'; VICTORY_BATCH_EXACT = '0'; VICTORY_GUARD_REST = '3000'; VICTORY_LOOP_GUARD = '1' } }
        'fg-nosnap' { return [ordered]@{ VICTORY_FG_SNAPSHOT = '0' } }
        'fg-min28' { return [ordered]@{ VICTORY_FG_MIN_FPS = '28' } }
        'tex-cold' { return [ordered]@{ VICTORY_TEXTURE_COLD_START = '1' } }
        'held-ab' { return [ordered]@{ VICTORY_HELD_LEVELS = '0' } }
        'held-copy-off' { return [ordered]@{ VICTORY_HELD_COPY_LEVELS = '0' } }
        'rt-lite-b16' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_BVH_BARRIER = 'batch' } }
        'rtoff-skip' { return [ordered]@{ VICTORY_BVH_SKIP = '1' } }
        'pace-free' { return [ordered]@{ VICTORY_FRAME_PACE = 'free'; VICTORY_TIMER_LOG = '1'; VICTORY_GPU_TIMES = '1' } }
        'fg-bars' { return [ordered]@{ VICTORY_FG_BARS = '1' } }
        'hang-safe' { return [ordered]@{ VICTORY_LEAVE_OUT = 'f16876929fa64f9f' } }
        'packed-off' { return [ordered]@{ VICTORY_PACKED_STORE = '0' } }
        'sections64' { return [ordered]@{ VICTORY_SECTION_MB = '64' } }
        'map-aside' { return [ordered]@{ VICTORY_ASYNC_SUBMIT = '1'; VICTORY_PAGE_MAP_ASIDE = '1' } }
        'mem-d' { return [ordered]@{ VICTORY_SECTION_MB = '64'; VICTORY_ASYNC_SUBMIT = '1'; VICTORY_PAGE_MAP_ASIDE = '1' } }        'fsr-newest' { return [ordered]@{ VICTORY_FSR_PROVIDER = 'newest' } }
        # beta16 A/B sets (teams E-I)
        'compact' { return [ordered]@{ VICTORY_COMPACT_SPARSE = '1' } }
        'stencil' { return [ordered]@{ VICTORY_STENCIL_GATHER = '1' } }
        'ldsneg' { return [ordered]@{ VICTORY_LDS_NEG_CAS = '1' } }
        'e-off' { return [ordered]@{ VICTORY_PLACE_BARRIERS = '0'; VICTORY_LANE_MASK = '0' } }
        'copyfit-off' { return [ordered]@{ VICTORY_COPY_FIT = '0' } }
        'askgap512' { return [ordered]@{ VICTORY_ASK_GAP_KB = '512' } }
        'refresh-adaptive' { return [ordered]@{ VICTORY_REFRESH_ADAPTIVE = '1' } }
        'detile-bands' { return [ordered]@{ VICTORY_DETILE_BANDS = '1' } }
        'texture-extras' { return [ordered]@{ VICTORY_ASK_GAP_KB = '512'; VICTORY_REFRESH_ADAPTIVE = '1'; VICTORY_DETILE_BANDS = '1' } }
        'mesh-link' { return [ordered]@{ VICTORY_MESH_LINK = '1' } }
        'rt-lite-bound' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_RT_REFLECT_BOUND = '1' } }
        'map-aside-split' { return [ordered]@{ VICTORY_PAGE_MAP_ASIDE = '1' } }
        'split-6core-off' { return [ordered]@{ VICTORY_SPLIT_MIN_CORES = '8' } }
        'mem-peel' { return [ordered]@{ VICTORY_MEMORY_PEEL = '2'; VICTORY_MEMORY_UINT4 = '1' } }
        'batch-trust' { return [ordered]@{ VICTORY_BATCH_TRUST = '1'; VICTORY_BATCH_EXACT = '1' } }
        'batch-trust-fenced' { return [ordered]@{ VICTORY_BATCH_TRUST = '1'; VICTORY_BATCH_EXACT = '1'; VICTORY_CLAMP_FENCED = '1' } }
        'rt-lite-ambcap' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_AMBIENT = '1'; VICTORY_AMBIENT_RT = '4' } }
        'mesh-old' { return [ordered]@{ VICTORY_MESH_ONE_DIM = '0' } }
        'guardrest-ab' { return [ordered]@{ VICTORY_GUARD_REST_AB = '3000:500' } }
        'guardrest500' { return [ordered]@{ VICTORY_GUARD_REST = '500' } }
        'askfirst' { return [ordered]@{ VICTORY_ASK_FIRST = '1' } }
        'askfirst-ab' { return [ordered]@{ VICTORY_ASK_FIRST = '1'; VICTORY_ASK_PRIORITY = 'ab' } }
        'offline' { return [ordered]@{ VICTORY_ASK_FIRST = '1'; VICTORY_OFF_LINE = '1' } }
        'composer' { return [ordered]@{ VICTORY_COMPOSER_ASIDE = '1' } }
        'fssm' { return [ordered]@{ VICTORY_FSSM_PLAIN = '1' } }
        'loopguard-off' { return [ordered]@{ VICTORY_LOOP_GUARD = '0' } }
        'fsr-cadence-raw' { return [ordered]@{ VICTORY_FSR_PRESENT_STATS = '2' } }
        'map-once' { return [ordered]@{ VICTORY_MAP_ONCE = '1' } }
        'readback-pool-ab' { return [ordered]@{ VICTORY_READBACK_POOL = 'ab' } }
        'copy-beside' { return [ordered]@{ VICTORY_COPY_BESIDE = '1' } }
        'b14-cpu-off' { return [ordered]@{ VICTORY_SUBMIT_SPLIT = '0'; VICTORY_RELAY_COPY = '0'; VICTORY_QUEUE_POST = '0'; VICTORY_PRELUDE_AWAY = '0'; VICTORY_GUARD_SPIN = '0' } }
        'split-all-rtlite' { return [ordered]@{ VICTORY_SUBMIT_SPLIT = '1'; VICTORY_RELAY_COPY = '1'; VICTORY_QUEUE_POST = '1'; VICTORY_TEXTURE_TURN_MAX = '64'; VICTORY_PRELUDE_AWAY = '1'; VICTORY_GUARD_SPIN = '50'; VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0' } }
        'b14-tex-allkinds' { return [ordered]@{ VICTORY_NEUTRAL_ALL_KINDS = '1' } }
        'b14-unordered-off' { return [ordered]@{ VICTORY_UNORDERED_NOW_KB = '0' } }
        'b14-pinflips-off' { return [ordered]@{ VICTORY_PIN_FLIPS = '0' } }
        'b14-spans-off' { return [ordered]@{ VICTORY_SPANS_QUICK = '0' } }
        'port-constants' { return [ordered]@{ VICTORY_PORT_CONSTANTS = '1' } }
        'b13-tex-new' { return [ordered]@{ VICTORY_PC_HOLES = '1'; VICTORY_POOL_TIGHT_FIT = '1'; VICTORY_RESTING_NOT_ROOM = '1'; VICTORY_COMMIT_GROWTH = '1'; VICTORY_WARM_BAD = '1' } }
        'b13-defaults-off' { return [ordered]@{ VICTORY_PC_HOLES = '0'; VICTORY_POOL_TIGHT_FIT = '0'; VICTORY_RESTING_NOT_ROOM = '0'; VICTORY_COMMIT_GROWTH = '0'; VICTORY_WARM_BAD = '0'; VICTORY_COMPILER_GUARD = '0'; VICTORY_REFUSED_KEEP = '0'; VICTORY_PRESENT_ALONE = '0'; VICTORY_XMA_PRIORITY = '0'; VICTORY_LATENCY_OWED = '0'; VICTORY_ALIAS_COMMITTED = '1'; VICTORY_LAND_KEEP_ANSWERED = '0' } }
        'upload-pool' { return [ordered]@{ VICTORY_UPLOAD_POOL = '1' } }
        'guards-off' { return [ordered]@{ VICTORY_COMPILER_GUARD = '0'; VICTORY_COMMIT_GROWTH = '0' } }
        # beta13 ray tracing: textures before BVH arenas (default on) turned off, and the RT sets with the
        # opt-in RT speed switches (VIctory-NVIDIA #3067, #3063, #2993; RT_INPUTS/REHYDRATE per #3265).
        'rt-textures-old' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_RT_TEXTURES_FIRST = '0'; VICTORY_PC_HOLES = '0'; VICTORY_BVH_RECLAIM = '0'; VICTORY_POOL_TIGHT_FIT = '0'; VICTORY_RESTING_NOT_ROOM = '0' } }
        'rt-lite-b13' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_BVH_HELD_MB = '1536'; VICTORY_D3D12_DRED = '0'; VICTORY_RT_INPUTS = '1'; VICTORY_REHYDRATE_INPUTS = '1'; VICTORY_BVH_INVERTED_MISS = '1'; VICTORY_BVH_COHERENT_GLC = '1'; VICTORY_SHADER_LOOP_LIMIT_OF = 'caa78b8ca62bc3d6:32,28918b7150a7aad5:32' } }
        'rt-b13' { return [ordered]@{ VICTORY_RT_NATIVE = '1'; VICTORY_RT_SIZES_CPU = '1'; VICTORY_RT_UPDATE_KEEPS = '1'; VICTORY_REHYDRATE_INPUTS = '1'; VICTORY_RT_INPUTS = '1'; VICTORY_BVH_AHEAD = '1'; VICTORY_SEAM_LOADS = '1'; VICTORY_D3D12_DRED = '0'; VICTORY_EARLY_DEPTH = '0'; VICTORY_BVH_INVERTED_MISS = '1'; VICTORY_BVH_COHERENT_GLC = '1'; VICTORY_SHADER_LOOP_LIMIT_OF = 'caa78b8ca62bc3d6:32,28918b7150a7aad5:32'; VICTORY_LOADED_JOINS_DATA = '1' } }
        default { return [ordered]@{} }
    }
}
$launchParameters = @{} + $PSBoundParameters
if (!$SettingsFile) { $SettingsFile = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy/amd-settings.txt' }
# Only these keys and values are taken from the menu's file; anything else in it is ignored.
$menuAllowed = [ordered]@{
    VICTORY_MENU_PICTURE = @('series-s-fsr','series-s','1080p-to-1440p','native-1440p','series-x','1080p-fsr')
    VICTORY_MENU_FSR_QUALITY = @('quality','balanced','performance')
    VICTORY_MENU_FRAMEGEN = @('0','2')
    VICTORY_FPS_LINE = @('0','1'); VICTORY_PANEL = @('0','1')
    # The F1 menu's INTERIOR LIGHT: the least light of an unlit room; '0': the game's own.
    VICTORY_AMBIENT_FLOOR = @('0','low','medium','high')
    # The F1 menu's AMD FSR VERSION: '' the DLL's own (4.1.2 where offered), 3.1 or 4.
    VICTORY_FSR_VERSION = @('','3.1','4')
    VICTORY_FULLSCREEN = @('','1'); VICTORY_IME_ENGLISH = @('','1')
    # '' (saves of beta.20 and beta.21): this start's own, the mouse camera on.
    VICTORY_MOUSE_CAPTURE = @('','0','1')
    # The F1 menu's FPS LIMIT: real frames a second at most; '': none.
    VICTORY_FPS_CAP = @('','20','24','30','40','50','60','90','120','144')
    VICTORY_MOUSE_SENSITIVITY = @('0.5','1','1.5','2','3'); VICTORY_MOUSE_INVERT_Y = @('0','1')
    VICTORY_KEY_A = @('','32','69','70'); VICTORY_KEY_B = @('','27','71','81')
    VICTORY_KEY_X = @('','82','69','70'); VICTORY_KEY_Y = @('','84','81','71')
    VICTORY_PAD_A = @('','B','X','Y'); VICTORY_PAD_B = @('','A','X','Y')
    VICTORY_PAD_X = @('','A','B','Y'); VICTORY_PAD_Y = @('','A','B','X')
    VICTORY_DISCORD_PRESENCE = @('','0')
    VICTORY_ANISOTROPY = @('','16','title')
}
$menuSaved = [ordered]@{}
if (!$IgnoreSavedSettings -and (Test-Path -LiteralPath $SettingsFile -PathType Leaf)) {
    foreach ($line in Get-Content -LiteralPath $SettingsFile -TotalCount 200) {
        # Case-sensitive: the menu writes these exactly; the runtime takes its values in lower case.
        if ($line -cmatch '^\s*(VICTORY_[A-Z0-9_]+)\s*=\s*(.*?)\s*$' -and $menuAllowed.Contains($matches[1]) -and $matches[2] -cin $menuAllowed[$matches[1]]) {
            $menuSaved[$matches[1]] = $matches[2]
        }
    }
}
switch ($menuSaved['VICTORY_MENU_PICTURE']) {
    'series-s-fsr' { $Console = 'series-s'; $Picture = 'default'; $FsrUpscale = $false; $FsrFrameGeneration = $true; $FrameGenerationStartOff = ($menuSaved['VICTORY_MENU_FRAMEGEN'] -ne '2') }
    'series-s' { $Console = 'series-s'; $Picture = 'default'; $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false }
    { $_ -in '1080p-to-1440p','native-1440p' } { $Console = 'series-x'; $Picture = $_; $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false }
    'series-x' { $Console = 'series-x'; $Picture = 'default'; $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false }
    '1080p-fsr' { $Console = 'series-x'; $Picture = '1080p-fsr'; $FsrUpscale = $false; $FsrFrameGeneration = $true; $FrameGenerationStartOff = ($menuSaved['VICTORY_MENU_FRAMEGEN'] -ne '2') }
}
# Frame generation alone (the picture unchanged): on or off at the start where it can run.
if ($menuSaved.Contains('VICTORY_MENU_FRAMEGEN') -and $FsrFrameGeneration) { $FrameGenerationStartOff = $menuSaved['VICTORY_MENU_FRAMEGEN'] -ne '2' }
# '' (older saves, the launcher's recommended) and '16': 16x, the default since beta16B; 'title': the game's own.
if ($menuSaved.Contains('VICTORY_ANISOTROPY')) { $Anisotropy = $(if ($menuSaved['VICTORY_ANISOTROPY'] -eq 'title') { 'title' } else { '16' }) }
if ($menuSaved.Contains('VICTORY_MENU_FSR_QUALITY')) { $FsrQuality = $menuSaved['VICTORY_MENU_FSR_QUALITY'] }
if ($menuSaved.Count) { Write-Host ('F1 menu settings applied: ' + (@($menuSaved.Keys | ForEach-Object { $_ + '=' + $menuSaved[$_] }) -join ', ') + '. Use -IgnoreSavedSettings to start without them.') }
# The 1080p scene upscaled by PC FSR picks its own scale (1.33x: 1920x1080 to 2560x1440).
# The F1 menu keeps showing the player's own FSR choice (its list has no 'ultra-quality').
$menuFsrQuality = $(if ($FsrQuality -eq 'ultra-quality') { 'quality' } else { $FsrQuality })
if ($Picture -eq '1080p-fsr') {
    if (!$FsrUpscale -and !$FsrFrameGeneration) { $FsrUpscale = $true }
    $FsrQuality = 'ultra-quality'
}
if ($FrameGenerationStartOff -and !$FsrFrameGeneration) { throw 'FrameGenerationStartOff requires FsrFrameGeneration.' }
if ($Picture -ne 'default') {
    if ($Console -ne 'series-x') { throw 'A 1440p picture needs -Console series-x.' }
    if ($Picture -ne '1080p-fsr' -and ($FsrUpscale -or $FsrFrameGeneration)) { throw 'A 1440p picture uses the title''s own temporal upscaling; leave the PC FSR switches off.' }
}

function Invoke-DirectRuntime([string]$Program,[string[]]$RuntimeArguments,[string]$StderrLog) {
    $start=[Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardOutput=$true
    $start.RedirectStandardError=$true
    # Preserve script-executable support used by tools and synthetic fixtures.
    if ([IO.Path]::GetExtension($Program) -eq '.ps1') {
        $start.FileName=(Get-Command pwsh -ErrorAction Stop).Source
        foreach($arg in @('-NoProfile','-File',$Program)){$start.ArgumentList.Add($arg)}
    }
    foreach($arg in $RuntimeArguments){$start.ArgumentList.Add($arg)}
    $stdout=$null;$stderr=$null;$process=$null
    try {
        $stdout=[IO.File]::Open($StderrLog+'.stdout.log',[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::ReadWrite)
        $stderr=[IO.File]::Open($StderrLog,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::ReadWrite)
        $process=[Diagnostics.Process]::Start($start)
        $outTask=$process.StandardOutput.BaseStream.CopyToAsync($stdout)
        $errTask=$process.StandardError.BaseStream.CopyToAsync($stderr)
        while(!$process.WaitForExit(1000)) {
            if($outTask.IsFaulted -or $errTask.IsFaulted){throw 'Runtime output capture failed.'}
        }
        $null=$outTask.GetAwaiter().GetResult();$null=$errTask.GetAwaiter().GetResult()
        return $process.ExitCode
    } finally {
        if($process){if(!$process.HasExited){$process.Kill($true);$process.WaitForExit()};$process.Dispose()}
        if($stdout){$stdout.Dispose()};if($stderr){$stderr.Dispose()}
    }
}
$root = Split-Path $PSScriptRoot -Parent
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = $env:VICTORY_GAME_DIR }
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = Read-Host 'Folder containing your authorized local game installation' }
$folder = Get-Item -LiteralPath $GameDirectory -ErrorAction Stop
if (!$folder.PSIsContainer) { throw 'GameDirectory must be a directory.' }
$image = Join-Path $folder.FullName 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $image -PathType Leaf)) { throw 'The required local title executable is missing.' }
if (!$Executable) { $Executable = Join-Path $root 'victory-amd.exe' }
if (!(Test-Path -LiteralPath $Executable -PathType Leaf)) { throw 'victory-amd.exe is missing; extract the complete release package or pass -Executable.' }
# Bind the private capture to the artifact actually selected, rather than the source tree HEAD.
$Executable = (Resolve-Path -LiteralPath $Executable).Path
$runtimeHash = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash.ToLowerInvariant()
$manifestPath = Join-Path (Split-Path $Executable -Parent) 'build-info.json'
$manifest = $null
if (Test-Path -LiteralPath $manifestPath -PathType Leaf) {
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    if ($manifest.executable -ne [IO.Path]::GetFileName($Executable) -or $manifest.sha256 -ne $runtimeHash) {
        throw 'Selected runtime does not match its build manifest.'
    }
}
# A znver2 build on a processor without AVX2, BMI2 or FMA ends at its first such instruction (0xC000001D)
# before it can say anything: said here instead. (An Intel processor with them runs it.)
if ($manifest -and $manifest.PSObject.Properties['cpuTarget'] -and $manifest.cpuTarget -eq 'znver2' -and $env:VICTORY_SKIP_CPU_CHECK -ne '1') {
    $missingCpu = Get-MissingCpuFeatures
    if ($missingCpu.Count) {
        throw ("This processor lacks " + ($missingCpu -join ', ') + ", which this build (znver2) needs: it would close at once with no message. Use the generic build of VIctory Bogdy AMD (the windows-x64-generic ZIP; in the launcher choose the generic processor build). A processor without AVX2 cannot run the title at all. VICTORY_SKIP_CPU_CHECK=1 starts anyway.")
    }
}
if (!$InspectOnly -and !$SkipPreparation -and $CacheProfile -eq 'amd-preload-v1') {
    # Prepared with this start's comparison set: 'rt' changes the shader cache key (VICTORY_SEAM_LOADS,
    # VICTORY_EARLY_DEPTH) and the ray tracing sets make pipelines a run without them never records,
    # so a set prepared without its switches would make them during play instead.
    $prepareArgs = @{ Executable = $Executable; GameDirectory = $folder.FullName; PerformanceProfile = $PerformanceProfile }
    $experimentSwitches = Get-RunSwitches $Experiment
    if ($experimentSwitches.Count) { $prepareArgs['RuntimeSwitches'] = $experimentSwitches }
    # A start given its own log folder keeps the preparation log there too.
    if ($LogDirectory) { $prepareArgs['LogDirectory'] = $LogDirectory }
    & (Join-Path $PSScriptRoot 'PREPARE_AMD.ps1') @prepareArgs
    # Completed (PREPARE_AMD.ps1 throws otherwise): the AMD launcher counts ray tracing preparations from this file.
    if ($Experiment -ne 'none') {
        try { Add-Content -LiteralPath (Join-Path (Split-Path $Executable -Parent) 'prepared-sets.txt') -Value $Experiment -Encoding utf8 } catch { Write-Warning ('Could not note the completed preparation: ' + $_.Exception.Message) }
    }
}
if ($FsrUpscale -or $FsrFrameGeneration) {
    if (!$FidelityFxDirectory) { $FidelityFxDirectory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy/providers/fidelityfx-v2.4.0' }
    $required = @('amd_fidelityfx_upscaler_dx12.dll')
    if ($FsrFrameGeneration) { $required += @('amd_fidelityfx_loader_dx12.dll','amd_fidelityfx_framegeneration_dx12.dll') }
    foreach ($name in $required) {
        if (!(Test-Path -LiteralPath (Join-Path $FidelityFxDirectory $name) -PathType Leaf)) {
            # Asked by the F1 menu alone (not by this start's own switches): start without PC FSR.
            if ($FsrFallback -or ($menuSaved['VICTORY_MENU_PICTURE'] -in 'series-s-fsr','1080p-fsr' -and !$launchParameters.ContainsKey('FsrUpscale') -and !$launchParameters.ContainsKey('FsrFrameGeneration'))) {
                Write-Warning 'AMD FSR was asked for, but the AMD PC SDK is missing (scripts/INSTALL_AMD_FSR.ps1). Starting without PC FSR.'
                $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false
                # The title's own 1080p-to-1440p instead of the PC FSR one.
                if ($Picture -eq '1080p-fsr') {
                    $Picture = '1080p-to-1440p'
                    $FsrQuality = $(if ($menuSaved.Contains('VICTORY_MENU_FSR_QUALITY')) { $menuSaved['VICTORY_MENU_FSR_QUALITY'] } else { 'quality' })
                }
                break
            }
            throw 'AMD PC SDK is missing. Run scripts/INSTALL_AMD_FSR.ps1 or pass -FidelityFxDirectory.'
        }
    }
}
$privateRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy'
$runtimeHome = if ($CacheProfile -eq 'alpha') { $privateRoot } else { Join-Path $privateRoot 'amd-preload-v1' }
if (!$LogDirectory) { $LogDirectory = Join-Path $runtimeHome 'logs' }
New-Item -ItemType Directory -Path $LogDirectory -Force | Out-Null
$startState.LogDirectory = $LogDirectory
$log = Join-Path $LogDirectory ((Get-Date -Format yyyyMMdd-HHmmss-fff) + '-' + [guid]::NewGuid().ToString('N').Substring(0,8) + '-runtime.log')
$previous = @{}
foreach ($key in [Environment]::GetEnvironmentVariables('Process').Keys) {
    if ($key -like 'VICTORY_*') { $previous[$key] = [Environment]::GetEnvironmentVariable($key,'Process') }
}
try {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$null,'Process') }
    $env:VICTORY_GAME_DIR = $folder.FullName
    $env:VICTORY_HOME = $runtimeHome
    $env:VICTORY_CACHE_DIR = Join-Path $runtimeHome 'cache'
    $env:VICTORY_DATA_DIR = Join-Path $privateRoot 'data'
    # An explicitly configured external table file is private and optional.
    if ($previous.ContainsKey('VICTORY_BCPACK_TABLES')) { $env:VICTORY_BCPACK_TABLES = $previous['VICTORY_BCPACK_TABLES'] }
    # The small-card profile (cards with 8 GB or less; the runtime decides by the card): 0, 1, 6, 8 or auto.
    if ($smallCardAsked -in '0','1','6','8','auto','on','off') { $env:VICTORY_SMALL_CARD = $smallCardAsked }
    # The player's own Discord opt-out (process variable) is kept; -NoDiscordPresence is the switch.
    $presenceOff = $NoDiscordPresence -or ($previous.ContainsKey('VICTORY_DISCORD_PRESENCE') -and $previous['VICTORY_DISCORD_PRESENCE'] -eq '0')
    # The menu's saved choice decides over both (a restart from the menu inherits the old run's variables).
    if ($menuSaved.Contains('VICTORY_DISCORD_PRESENCE')) { $presenceOff = $menuSaved['VICTORY_DISCORD_PRESENCE'] -eq '0' }
    if ($presenceOff) { $env:VICTORY_DISCORD_PRESENCE = '0' }
    switch ($Picture) {
        '1080p-to-1440p' { $env:VICTORY_RENDER_1080P = '1' }
        'native-1440p' { $env:VICTORY_NATIVE_1440P = '1' }
        # The 1440p output; the scene size comes from --fsr-quality ultra-quality (VICTORY_DLSS_MODE).
        '1080p-fsr' { $env:VICTORY_RENDER_1080P = '1' }
    }
    # The F1 menu: where it saves, what it shows as this start's choices, the saved display
    # switches, and how it starts this launcher again with the same arguments.
    $env:VICTORY_MENU_FILE = $SettingsFile
    $env:VICTORY_MENU_PICTURE = $(if ($Picture -ne 'default') { $Picture } elseif ($Console -eq 'series-x') { 'series-x' } elseif ($FsrUpscale -or $FsrFrameGeneration) { 'series-s-fsr' } else { 'series-s' })
    $env:VICTORY_MENU_FSR_QUALITY = $menuFsrQuality
    $env:VICTORY_MENU_FRAMEGEN = $(if ($FsrFrameGeneration -and !$FrameGenerationStartOff) { '2' } else { '0' })
    # Shown as they are: the FPS line is on and the stats panel off unless saved otherwise.
    $env:VICTORY_FPS_LINE = $(if ($menuSaved.Contains('VICTORY_FPS_LINE')) { $menuSaved['VICTORY_FPS_LINE'] } else { '1' })
    $env:VICTORY_PANEL = $(if ($menuSaved.Contains('VICTORY_PANEL')) { $menuSaved['VICTORY_PANEL'] } else { '0' })
    $env:VICTORY_AMBIENT_FLOOR = $(if ($menuSaved.Contains('VICTORY_AMBIENT_FLOOR')) { $menuSaved['VICTORY_AMBIENT_FLOOR'] } else { '0' })
    foreach ($key in 'VICTORY_FULLSCREEN','VICTORY_IME_ENGLISH') {
        if ($menuSaved.Contains($key) -and $menuSaved[$key] -ne '') { [Environment]::SetEnvironmentVariable($key,$menuSaved[$key],'Process') }
    }
    # PowerShell 7 both waits in the menu's new console (VICTORY_MENU_SHELL) and runs this launcher:
    # Windows PowerShell 5.1 drops empty arguments and splits a quoted folder ending in '\'.
    $shell = @(Get-Command pwsh -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source)
    $env:VICTORY_MENU_PLAY = $(if ($shell.Count) { $shell[0] } else { (Get-Process -Id $PID).Path })
    $env:VICTORY_MENU_SHELL = $env:VICTORY_MENU_PLAY
    # Every character PowerShell reads as a single quote is doubled inside one.
    $quote = { param($v) "'" + (([string]$v) -replace "(['\u2018\u2019\u201A\u201B])",'$1$1') + "'" }
    $relaunch = @('-NoProfile','-ExecutionPolicy','RemoteSigned','-File',(& $quote $PSCommandPath))
    # The same start again, with the folder and runtime this one found; not the one-start-only switches.
    $launchParameters['GameDirectory'] = $folder.FullName
    $launchParameters['Executable'] = $Executable
    foreach ($name in $launchParameters.Keys) {
        if ($name -in 'IgnoreSavedSettings','InspectOnly') { continue }
        $value = $launchParameters[$name]
        if ($value -is [System.Management.Automation.SwitchParameter]) { if ($value.IsPresent) { $relaunch += "-$name" } }
        elseif ($null -ne $value -and [string]$value -ne '') { $relaunch += @("-$name",(& $quote $value)) }
    }
    $env:VICTORY_MENU_ARGS = $relaunch -join ' '
    $env:VICTORY_ANISOTROPY = $Anisotropy
    foreach ($pair in (Get-RunSwitches $Experiment).GetEnumerator()) { [Environment]::SetEnvironmentVariable($pair.Key,$pair.Value,'Process') }
    # The player's own saved choices decide over this start's sets: the mouse camera (on in the defaults, so
    # "off" in F1 did nothing before beta.22), the frame cap, and the mouse speed, inverted Y and key and pad
    # assignments, which the menu saved and no start applied before beta.22.
    foreach ($key in @($menuSaved.Keys | Where-Object { $_ -in 'VICTORY_MOUSE_CAPTURE','VICTORY_FPS_CAP','VICTORY_MOUSE_SENSITIVITY','VICTORY_MOUSE_INVERT_Y','VICTORY_FSR_VERSION' -or $_ -like 'VICTORY_KEY_*' -or $_ -like 'VICTORY_PAD_*' })) {
        if ($menuSaved[$key] -ne '') { [Environment]::SetEnvironmentVariable($key,$menuSaved[$key],'Process') }
    }
    # One-variable experiment: translation settings, PSOs and frame generation are unchanged.
    if ($TextureNoWait) { $env:VICTORY_TEXTURE_NO_WAIT = '1' }
    if ($null -ne $PipelineWaitMs) { $env:VICTORY_PIPELINE_WAIT_MS = [string]$PipelineWaitMs }
    $capture = [ordered]@{
        CapturedUtc=[DateTime]::UtcNow.ToString('o')
        Executable=$Executable; ExecutableSha256=$runtimeHash
        SourceCommit=$(if ($manifest) { $manifest.sourceCommit } else { $null })
        SourceDirty=$(if ($manifest) { $manifest.sourceDirty } else { $null })
        BuildManifestVerified=($null -ne $manifest)
        Console=$Console; CacheProfile=$CacheProfile
        InspectOnly=[bool]$InspectOnly; SkipPreparation=[bool]$SkipPreparation
        TextureNoWait=[bool]$TextureNoWait
        PerformanceProfile=$PerformanceProfile
        FsrUpscaleRequested=[bool]($FsrUpscale -or $FsrFrameGeneration)
        FsrFrameGenerationRequested=[bool]$FsrFrameGeneration
        FsrQuality=$FsrQuality
        FrameGenerationStartOff=[bool]$FrameGenerationStartOff
        TextureRoomPercent=$TextureRoomPercent
        TextureTargetReserveMB=$TextureTargetReserveMB
        RecordingMode=$RecordingMode;AllowTearingRequested=[bool]$AllowTearing
        DiscordPresence=$(if ($presenceOff) { 'off (player opt-out)' } else { 'optional; Discord settings apply' })
        Picture=$Picture
        Anisotropy=$Anisotropy
        Experiment=$Experiment
        MenuSettingsApplied=@($menuSaved.Keys)
        OutputMode=$(if($NoConsole){'direct-files'}else{'console-tee'})
        RuntimeStderrLog=$log
        RuntimeStdoutLog=$(if($NoConsole){$log+'.stdout.log'}else{$log})
        LauncherOverrides=$(
            $o = @{}
            if ($TextureNoWait) { $o['VICTORY_TEXTURE_NO_WAIT'] = '1' }
            if ($null -ne $PipelineWaitMs) { $o['VICTORY_PIPELINE_WAIT_MS'] = [string]$PipelineWaitMs }
            if ($Picture -eq '1080p-to-1440p') { $o['VICTORY_RENDER_1080P'] = '1' }
            if ($Picture -eq '1080p-fsr') { $o['VICTORY_RENDER_1080P'] = '1' }
            if ($Picture -eq 'native-1440p') { $o['VICTORY_NATIVE_1440P'] = '1' }
            $o['VICTORY_ANISOTROPY'] = $Anisotropy
            foreach ($pair in (Get-RunSwitches $Experiment).GetEnumerator()) { $o[$pair.Key] = $pair.Value }
            foreach ($key in @($menuSaved.Keys | Where-Object { $_ -in 'VICTORY_MOUSE_CAPTURE','VICTORY_FPS_CAP','VICTORY_MOUSE_SENSITIVITY','VICTORY_MOUSE_INVERT_Y','VICTORY_AMBIENT_FLOOR','VICTORY_FSR_VERSION' -or $_ -like 'VICTORY_KEY_*' -or $_ -like 'VICTORY_PAD_*' })) {
                if ($menuSaved[$key] -ne '') { $o[$key] = $menuSaved[$key] }
            }
            $o
        )
        Notes='Private launch metadata. Requests are not proof of feature activation. Correlate runtime provider and presentation counters; no FPS inferred.'
    }
    $capture | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath ($log + '.launch.json') -Encoding utf8
    Write-Host ('Texture refresh: ' + $(if ($TextureNoWait) { 'explicit nonblocking override' } elseif ($PerformanceProfile -eq 'portable') { 'portable profile' } else { 'baseline profile' }))
    Write-Host 'Experimental runtime. Stable gameplay, FSR and 30 real FPS have not been verified.'
    Write-Host 'Licensing is not granted automatically. Required external codec tables are not included.'
    $startState.Stage = 'the runtime ran'; $startState.Log = $log
    if ($InspectOnly) {
        if($NoConsole){$result=Invoke-DirectRuntime $Executable @('inspect',$image) $log}
        else { & $Executable inspect $image 2>&1 | Tee-Object -FilePath $log; $result=$LASTEXITCODE }
    }
    else {
        $runArgs = @('run',$image,'--execute','--console',$Console)
        if ($PerformanceProfile -eq 'portable') { $runArgs += @('--performance-profile','portable') }
        if ($RecordingMode -ne 'profile') { $runArgs += @('--recording-mode',$RecordingMode) }
        if ($AllowTearing) { $runArgs += '--allow-tearing' }
        if ($null -ne $TextureRoomPercent) { $runArgs += @('--texture-room-percent',[string]$TextureRoomPercent) }
        if ($null -ne $TextureTargetReserveMB) { $runArgs += @('--texture-target-reserve-mb',[string]$TextureTargetReserveMB) }
        if ($FrameGenerationStartOff) { $runArgs += '--framegen-start-off' }
        if ($presenceOff) { $runArgs += '--no-discord-presence' }
        if ($FsrUpscale -or $FsrFrameGeneration) {
            $runArgs += @('--fidelityfx-dir',$FidelityFxDirectory,'--fsr-quality',$FsrQuality)
            if ($FsrFrameGeneration) { $runArgs += '--fsr-framegen' } else { $runArgs += '--fsr-upscale' }
        }
        if($NoConsole){$result=Invoke-DirectRuntime $Executable $runArgs $log}
        else { & $Executable @runArgs 2>&1 | Tee-Object -FilePath $log; $result=$LASTEXITCODE }
    }
    $capture['EndedUtc']=[DateTime]::UtcNow.ToString('o');$capture['ExitCode']=$result
    $capture | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath ($log + '.launch.json') -Encoding utf8
    Write-Host "Private log: $log"
    Write-Host 'Do not upload this raw log without removing private and proprietary details.'
    if ($result -eq 0) {
        # The last start ended well: the launcher shows nothing.
        try { [ordered]@{ EndedUtc = [DateTime]::UtcNow.ToString('o'); Ok = $true; Stage = 'the runtime ran'; ExitCode = 0; ExitCodeHex = '0x00000000'; Reason = $null; LogFile = (Split-Path $log -Leaf) } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $LogDirectory 'last-start.json') -Encoding utf8 } catch { }
    }
    if ($result -ne 0) {
        $startState.ExitCode = $result
        $hex=[Convert]::ToString([int]$result,16).PadLeft(8,'0').ToUpperInvariant()
        throw "Runtime exited with code $result (0x$hex). Inspect the private log."
    }
} finally {
    foreach ($key in @([Environment]::GetEnvironmentVariables('Process').Keys | Where-Object { $_ -like 'VICTORY_*' })) {
        [Environment]::SetEnvironmentVariable($key,$null,'Process')
    }
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key],'Process') }
}
