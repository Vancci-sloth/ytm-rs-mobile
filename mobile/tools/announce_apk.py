"""Tell installed apps that a new APK is out.

Writes latest.json on the repository's `android-release` branch, which the app reads a
few seconds after it opens (mobile/app/ui/NewVersion.tsx): an app whose native code isn't
the announced build's shows the notes, Later, and Download, which opens the build's page
on Expo. Only the branch changes; nothing in the working tree is touched.

Run it after `eas build` finishes, with the build's id (in the build's link):

    python mobile/tools/announce_apk.py <build-id> --notes "Songs start faster on mobile data."
    python mobile/tools/announce_apk.py <build-id> --notes "..." --dry-run   # print, don't push

The notes are shown as they are written: write them in the language the app's people read.
A build that only changes JavaScript needs no announcing: it has the same runtime, and an
Expo update (`eas update --channel apk`) brings the change to the installed app.
"""

import argparse
import datetime
import json
import pathlib
import subprocess
import sys

BRANCH = "android-release"
REMOTE = "origin"
APP = pathlib.Path(__file__).resolve().parent.parent / "app"


def run(args, cwd=None, data=None):
    # Bytes both ways: in text mode Windows would turn the "\n" git reads into "\r\n".
    out = subprocess.run(args, cwd=cwd, input=None if data is None else data.encode("utf-8"), capture_output=True, shell=(sys.platform == "win32" and args[0] == "npx"))
    if out.returncode != 0:
        sys.exit(f"{' '.join(args)} failed:\n{out.stderr.decode('utf-8', 'replace').strip()}")
    return out.stdout.decode("utf-8")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("build", help="the EAS build's id")
    p.add_argument("--notes", required=True, help="what the new version brings, shown in the dialog")
    p.add_argument("--dry-run", action="store_true", help="print latest.json without pushing it")
    a = p.parse_args()

    build = json.loads(run(["npx", "--yes", "eas-cli@latest", "build:view", a.build, "--json"], cwd=APP))
    if build.get("status") != "FINISHED" or build.get("platform") != "ANDROID":
        sys.exit(f"build {a.build} is {build.get('platform')} {build.get('status')}, not a finished Android build")
    runtime = (build.get("runtime") or {}).get("version")
    if not runtime:
        sys.exit(f"build {a.build} has no runtime version: was it built with expo-updates?")
    expo = json.loads((APP / "app.json").read_text(encoding="utf-8"))["expo"]
    url = f"https://expo.dev/accounts/{expo['owner']}/projects/{expo['slug']}/builds/{a.build}"

    latest = {
        "runtime": runtime,
        "url": url,
        "notes": a.notes.strip(),
        "build": a.build,
        "at": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
    }
    text = json.dumps(latest, ensure_ascii=False, indent=2) + "\n"
    print(text, end="")
    if a.dry_run:
        return

    # A commit of latest.json alone on top of the branch, made without a checkout.
    subprocess.run(["git", "fetch", "-q", REMOTE, BRANCH], capture_output=True)
    parent = subprocess.run(["git", "rev-parse", "-q", "--verify", f"refs/remotes/{REMOTE}/{BRANCH}"], capture_output=True, text=True).stdout.strip()
    blob = run(["git", "hash-object", "-w", "--stdin"], data=text).strip()
    tree = run(["git", "mktree"], data=f"100644 blob {blob}\tlatest.json\n").strip()
    commit = run(["git", "commit-tree", tree, *(["-p", parent] if parent else []), "-m", f"Announce Android build {a.build}"]).strip()
    run(["git", "push", "-q", REMOTE, f"{commit}:refs/heads/{BRANCH}"])
    print(f"announced on {BRANCH} ({commit[:7]}); installed apps see it within about five minutes")


if __name__ == "__main__":
    main()
