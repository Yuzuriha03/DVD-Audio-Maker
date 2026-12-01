"""Check the actual developer batch entrypoints with an isolated native cargo fixture."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
from msvc_env import msvc_environment

REPO = Path(__file__).resolve().parents[2]


def invoke(script, root, arguments=()):
    command = subprocess.list2cmdline([str(REPO / script), *arguments])
    command_line = subprocess.list2cmdline([os.environ.get("COMSPEC", "cmd.exe")]) + ' /d /s /c "' + command + '"'
    return subprocess.run(command_line, cwd=root, env=os.environ, capture_output=True)


def calls(log):
    return log.read_text().splitlines() if log.exists() else []


def main():
    with tempfile.TemporaryDirectory(prefix="dvda-buildcmd-") as temporary:
        root = Path(temporary)
        source = root / "fixture.c"
        source.write_text(r'''
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    FILE *log = fopen(getenv("DVDA_SCRIPT_CALL_LOG"), "ab");
    if (!log) return 12;
    for (int i=1; i<argc; ++i) fprintf(log, "%s%s", i==1 ? "" : "|", argv[i]);
    fputc('\n',log); fclose(log);
    const char *status = getenv("DVDA_SCRIPT_CARGO_STATUS");
    return status ? atoi(status) : 0;
}
''', encoding="ascii")
        native_env = msvc_environment()
        subprocess.run([native_env["CC"], "/nologo", "/TC", "/std:c17", "/O2", "/MT",
                        str(source), "/Fe:" + str(root / "cargo.exe"), "/Fo:" + str(root / "fixture.obj")],
                       env=native_env, check=True, capture_output=True)
        os.environ["PATH"] = str(root) + os.pathsep + os.environ["PATH"]
        os.environ["DVDA_SCRIPT_CARGO_STATUS"] = "0"
        profile = root / "profile with spaces.json"
        profile.write_text('{"Version":1,"Values":{}}', encoding="utf-8")
        log = root / "calls.txt"
        os.environ["DVDA_SCRIPT_CALL_LOG"] = str(log)
        os.environ.pop("DVDA_PACKAGE_VERSION", None)
        results = []
        scenarios = [([], 0), (["--dry-run"], 0), (["--profile", str(profile)], 0),
                     (["--dry-run", "--profile", str(profile)], 0),
                     (["--profile", str(profile), "--dry-run"], 0), ([], 3)]
        for arguments, status in scenarios:
            log.unlink(missing_ok=True)
            os.environ["DVDA_SCRIPT_CARGO_STATUS"] = str(status)
            result = invoke("build.cmd", root, arguments)
            recorded = calls(log)
            assert result.returncode == status, (arguments, result.returncode, result.stdout, result.stderr)
            assert len(recorded) == 1, (arguments, recorded)
            assert recorded[0].startswith("run|"), recorded
            assert "|prepare" not in recorded[0], recorded
            assert all("|--target|x86_64-pc-windows-msvc|" in call for call in recorded)
            assert ("|--dry-run" in recorded[0]) == ("--dry-run" in arguments)
            if "--profile" in arguments:
                assert "|--profile|" + str(profile) in recorded[0], recorded
            results.append({"script": "build.cmd", "arguments": arguments,
                            "cargo_status": status, "exit_code": result.returncode, "calls": recorded})
        os.environ["DVDA_SCRIPT_CARGO_STATUS"] = "0"
        for arguments, expected in [([], "|config"),
                                    (["config", "--config", str(profile)],
                                     "|config|--config|" + str(profile))]:
            log.unlink(missing_ok=True)
            result = invoke("cli.cmd", root, arguments)
            recorded = calls(log)
            assert result.returncode == 0 and len(recorded) == 1, (arguments, result, recorded)
            assert expected in recorded[0], (expected, recorded)
            assert "|--target|x86_64-pc-windows-msvc|" in recorded[0]
            if "--config" in arguments:
                assert "|--profile|" not in recorded[0], recorded
            results.append({"script": "cli.cmd", "arguments": arguments,
                            "exit_code": result.returncode, "calls": recorded})

        log.unlink(missing_ok=True)
        result = invoke("tools/win-build/build-all.cmd", root)
        recorded = calls(log)
        assert result.returncode == 0, (result.stdout, result.stderr, recorded)
        assert len(recorded) == 3, recorded
        assert recorded[0].startswith("build|") and "|-p|dvda-toolchain" in recorded[0], recorded
        version_line = next(line for line in (REPO / "apps/android/pubspec.yaml").read_text().splitlines()
                            if line.startswith("version:"))
        version = "v" + version_line.split()[1].split("+")[0]
        expected = [
            ("x86_64-pc-windows-msvc", "x64", "ffmpeg-static", "gui-only-author-v1.1"),
            ("aarch64-pc-windows-msvc", "arm64", "ffmpeg-arm64", "gui-only-author-v1.2"),
        ]
        for call, (triple, architecture, runtime, author) in zip(recorded[1:], expected, strict=True):
            assert call.startswith("run|") and "|-p|dvda-toolchain|--|package|" in call, call
            assert f"|--target|{triple}|" in call, call
            assert f"|--version|{version}|" in call, call
            assert f"build\\gui-only-release\\{architecture}" in call, call
            assert f"build\\msvc-native\\{runtime}\\install" in call, call
            assert f"build\\{author}\\{architecture}" in call, call
            assert f"build\\{author}\\{architecture}\\data" in call, call
            assert call.endswith("|--single-exe"), call
        results.append({"script": "tools/win-build/build-all.cmd", "default_gui_release": True,
                        "version": version, "exit_code": result.returncode, "calls": recorded})

        log.unlink(missing_ok=True)
        result = invoke("tools/win-build/build-all.cmd", root, ["--custom-marker"])
        recorded = calls(log)
        assert result.returncode == 0 and len(recorded) == 1, (result.stdout, result.stderr, recorded)
        assert recorded[0].startswith("run|") and recorded[0].endswith("|--single-exe|--custom-marker"), recorded
        results.append({"script": "tools/win-build/build-all.cmd", "custom_arguments": True,
                        "exit_code": result.returncode, "calls": recorded})

        for script in ("build.cmd", "cli.cmd", "gui.cmd", "gui-debug.cmd", "tools/win-build/build-all.cmd"):
            log.unlink(missing_ok=True)
            unavailable = dict(os.environ, DVDA_VSDEVCMD=str(root / "missing-VsDevCmd.bat"),
                               VSCMD_ARG_TGT_ARCH="")
            command = subprocess.list2cmdline([str(REPO / script)])
            command_line = subprocess.list2cmdline([os.environ.get("COMSPEC", "cmd.exe")]) + ' /d /s /c "' + command + '"'
            result = subprocess.run(command_line, cwd=root, env=unavailable, capture_output=True)
            assert result.returncode == 1 and not calls(log), (script, result.returncode, calls(log))
            assert b"Visual Studio" in result.stderr, (script, result.stderr)
            results.append({"script": script, "unavailable_msvc": True,
                            "exit_code": result.returncode, "calls": calls(log)})
        output = REPO / "build/rust-build-entrypoints-validation.json"
        output.write_text(json.dumps({"passed": len(results), "cases": results}, indent=2), encoding="utf-8")
        print(f"PASS: {len(results)} real build entrypoint cases; {output}")


if __name__ == "__main__":
    main()
