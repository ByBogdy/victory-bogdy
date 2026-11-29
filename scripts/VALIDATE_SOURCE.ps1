[CmdletBinding()]
param([switch]$AllowDirty)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
function Run-Git([string[]]$Arguments) {
    $result = & git -C $root @Arguments
    if ($LASTEXITCODE -ne 0) { throw 'Git validation command failed.' }
    return $result
}
if (!(Test-Path -LiteralPath (Join-Path $root 'LICENSE'))) { throw 'LICENSE is missing.' }
if (!$AllowDirty) {
    $dirty = @(Run-Git -Arguments @('status', '--porcelain'))
    if ($dirty.Count) { throw 'Commit the reviewed source before publishing.' }
}
$files = @(Run-Git -Arguments @('ls-files', '--cached', '--others', '--exclude-standard')) | Select-Object -Unique
if (!$files.Count) { throw 'No source files found.' }
$patterns = @(
    # Personal profile paths, also with doubled (escaped) or mixed separators.
    '(?i)[A-Z]:[\\/]+Users[\\/]+[^\\/\s"''<>]+',
    '(?i)\b(?:DESKTOP|LAPTOP)-[A-Z0-9]+\b',
    '(?i)discord(?:app)?\.com/api/(?:v\d+/)?webhooks/\d+/[A-Za-z0-9_-]+',
    # Discord bot/user tokens.
    '\b[MN][A-Za-z\d]{23,25}\.[\w-]{6}\.[\w-]{27,}\b',
    '\bgh[pousr]_[A-Za-z0-9]{20,}\b',
    '\bgithub_pat_[A-Za-z0-9_]{20,}\b',
    '-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----'
)
# E-mail addresses other than no-reply ones; third-party licence notices keep their authors' addresses.
$email = '(?i)\b(?!no-?reply@)[A-Z0-9._%+-]+@(?!(?:users\.)?noreply\.)[A-Z0-9.-]+\.[A-Z]{2,}\b'
foreach ($relative in $files) {
    $path = Join-Path $root $relative
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing tracked file: $relative" }
    $ext = [IO.Path]::GetExtension($relative).ToLowerInvariant()
    # The launcher (launcher/) is a web view: its JSON configuration, HTML, CSS and JavaScript are source too.
    $launcherWeb = $relative -match '^launcher/' -and $ext -in @('.json','.js','.html','.css')
    if (($ext -notin @('.rs','.toml','.lock','.md','.ps1','.cmd','.yml','.yaml','.gitignore','.gitattributes','.victory-root','.sh','') -and !$launcherWeb) -or
        $relative -match '(?i)(^|/)(logs|backups|cache|local|dependencies|\.secrets)/|^releases/|SYSTEM_AUDIT|PC_SETTINGS_BACKUP') {
        throw "Forbidden publication artifact: $relative"
    }
    $bytes = [IO.File]::ReadAllBytes($path)
    if ($bytes.Length -gt 2MB -or $bytes -contains 0) { throw "Non-source artifact: $relative" }
    $content = [Text.Encoding]::UTF8.GetString($bytes)
    foreach ($pattern in $patterns) {
        if ($content -match $pattern) { throw "Private data or credential pattern in: $relative" }
    }
    if ($relative -notmatch '(?i)THIRD_PARTY_NOTICES|LICENSE' -and $content -match $email) {
        throw "E-mail address in: $relative"
    }
    if ($ext -eq '.ps1') {
        $tokens = $null; $errors = $null
        $null = [Management.Automation.Language.Parser]::ParseFile($path, [ref]$tokens, [ref]$errors)
        if ($errors.Count) { throw "PowerShell parse error: $relative" }
    }
}
& (Join-Path $PSScriptRoot 'tests/PLAY_AMD.Tests.ps1')
& (Join-Path $PSScriptRoot 'tests/DISCORD_PRESENCE.Tests.ps1')
Push-Location $root
try {
    & cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'Rust formatting check failed.' }
    & cargo test --workspace --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed.' }
    & cargo clippy --workspace --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Rust lint failed.' }
    if (Test-Path -LiteralPath (Join-Path $root 'runtime/Cargo.toml')) {
        & cargo fmt --manifest-path runtime/Cargo.toml --all -- --check
        if ($LASTEXITCODE -ne 0) { throw 'Runtime formatting failed.' }
        & cargo check --manifest-path runtime/Cargo.toml --workspace --locked
        if ($LASTEXITCODE -ne 0) { throw 'Runtime compilation check failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-formats --lib
        if ($LASTEXITCODE -ne 0) { throw 'Format/texture codec tests failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-shader --lib scalar_codes_past_the_registers_do_not_panic
        if ($LASTEXITCODE -ne 0) { throw 'Scalar-code bounds regression failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-shader --lib identity_sensitive_
        if ($LASTEXITCODE -ne 0) { throw 'Buffer-size index identity regression failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-shader --lib array_lod_tests -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Array LOD fixture compilation failed (native validation is an explicit separate gate).' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-core --lib policy
        if ($LASTEXITCODE -ne 0) { throw 'Source-directory asset policy regression tests failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-hle --lib no_active_license_is_fabricated
        if ($LASTEXITCODE -ne 0) { throw 'Entitlement regression test failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-hle --lib hooked_windows_still_reach_the_title_procedure -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Window branding/child caption regression failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory --bin victory-amd bogdy_stats
        if ($LASTEXITCODE -ne 0) { throw 'Application frame-statistics integration test failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory --bin victory-amd preparation_worker_budget
        if ($LASTEXITCODE -ne 0) { throw 'Preparation worker-count validation test failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory --bin victory-amd amd_fsr_cli
        if ($LASTEXITCODE -ne 0) { throw 'AMD profile/FSR command validation failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory --bin victory-amd discord_presence -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Discord title-session policy/CLI regression failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib streamline -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Streamline/FSR regression tests failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib title_window_tests -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Title-window selection regression tests failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib alias_reference -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Alias lifetime reference regression tests failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib prelude_upload_tests -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Deferred texture host-write regression tests failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib beta6_queue_tests -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { throw 'Texture queue storage/order regressions failed.' }
        foreach ($filter in @('small_neighbours_stay', 'a_raw_twin_in_a_list_slot_is_moved_not_nulled', 'has_pending_follows_what_pending_holds', 'word_runs_are_the_dword_runs', 'only_plain_anisotropic_samplers_are_raised', 'host_list_budget_starts_empty_at_each_submission', 'gpu_readonly_tests', 'warp_batch_charges_every_execution', 'host::menu::tests', 'all_jobs_run_before_wide_returns', 'views_of_no_memory_take_no_place', 'rechecks_reach_past_the_loading_screens', 'the_looks_again_end_after_the_last_wait', 'the_one_asking_holds_everything_once', 'the_rest_of_the_one_asking_has_a_number_of_its_own', 'parked_recheck_tests', 'packed_neighbours', 'replaces_it', 'moves_to_its_new_span', 'start_of_a_packed_texture')) {
            & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib $filter -- --test-threads=1
            if ($LASTEXITCODE -ne 0) { throw "Beta.7 texture/asking regression failed: $filter" }
        }
        foreach ($filter in @('the_texture_queue', 'the_slots_due', 'slots_waiting_for_a_look_again', 'slots_held_for_lack_of_room')) {
            & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib $filter -- --test-threads=1
            if ($LASTEXITCODE -ne 0) { throw "Texture queue transition regression failed: $filter" }
        }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib pipeline::known
        if ($LASTEXITCODE -ne 0) { throw 'Recorded pipeline state/partial-write regression tests failed.' }
        & cargo test --manifest-path runtime/Cargo.toml --locked -p victory-gpu --lib shader_cache
        if ($LASTEXITCODE -ne 0) { throw 'Persistent shader-cache regression tests failed.' }
    }
} finally { Pop-Location }
Write-Output 'SOURCE_VALIDATED: no gameplay or performance claim is implied.'
