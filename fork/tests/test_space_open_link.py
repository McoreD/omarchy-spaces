"""Tests of fork/bin/space-open-link, with a fake `space`, `hyprctl` and
browser on PATH and everything in a temp folder. Run:
    python3 -I -m unittest discover -s fork/tests
"""

import importlib.machinery
import importlib.util
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "..", "bin", "space-open-link")

loader = importlib.machinery.SourceFileLoader("space_open_link", SCRIPT)
spec = importlib.util.spec_from_loader("space_open_link", loader)
sol = importlib.util.module_from_spec(spec)
loader.exec_module(sol)


def note(cmd, payload):
    return struct.pack("<H", len(payload) + 1) + bytes([cmd]) + payload


def ints(cmd, *values):
    return note(cmd, b"".join(struct.pack("<i", v) for v in values))


def page(tab, place, url, title):
    body = struct.pack("<iii", tab, place, len(url)) + url.encode()
    body += b"\0" * (-len(body) % 4)
    raw = title.encode("utf-16-le")
    body += struct.pack("<i", len(title)) + raw
    return note(6, struct.pack("<I", len(body)) + body)


def session(*windows):
    """windows: (id, [titles]) of regular windows, one tab per title."""
    out = b"SNSS\x03\0\0\0"
    tab_id = 100
    for wid, titles in windows:
        out += ints(9, wid, 0)
        for place, title in enumerate(titles):
            out += ints(0, wid, tab_id) + ints(2, tab_id, place)
            out += page(tab_id, 0, "https://x/", title) + ints(7, tab_id, 0)
            if place == 0:
                out += ints(8, wid, 0)
            tab_id += 1
    return out


def slurp(path):
    with open(path) as f:
        return f.read()


class Env:
    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = self.tmp.name
        self.home = os.path.join(t, "home")
        self.bin = os.path.join(t, "bin")
        self.fd = os.path.join(t, "fd")
        for d in (self.home, self.bin, self.fd):
            os.makedirs(d)
        self.config = os.path.join(self.home, ".config")
        self.data = os.path.join(self.home, ".local/share")
        self.state = os.path.join(self.home, ".local/state/omarchy-spaces")
        os.makedirs(os.path.join(self.data, "applications"))
        # What the fakes use, and no uwsm-app: apps run as they do outside a session.
        for tool in ("sh", "cat"):
            os.symlink(shutil.which(tool), os.path.join(self.bin, tool))
        self.chrome_log = os.path.join(t, "chrome-args")
        chrome = self.script("chrome", f'echo "$*" >> {self.chrome_log}')
        self.write(
            os.path.join(self.data, "applications/google-chrome.desktop"),
            f"[Desktop Entry]\nExec={chrome} %U\n",
        )
        self.write(os.path.join(t, "default"), "google-chrome.desktop\n")
        self.log = os.path.join(t, "calls")
        self.json("windows", {"windows": []})
        self.json("clients", [])
        self.json("current", {"space": "s1"})
        self.json("ls", {"spaces": [{"id": "s1", "folder": self.home}]})
        self.json("meta", {})
        self.json("active", {"address": "0x0"})
        self.script(
            "space",
            f"""
echo "space $* SPACE_ID=$SPACE_ID" >> {self.log}
case "$1" in current|browser) (
  p=$$; chain=""
  while [ "$p" -gt 1 ]; do
    chain="$chain $p"
    stat=$(cat /proc/$p/stat) || break
    rest=${{stat##*) }}; set -- $rest; p=$2
  done
  echo "chain:$chain" >> {self.log}-chain ) ;;
esac
case "$1 $2" in
  "window ls") cat {t}/windows.json ;;
  "current --json") cat {t}/current.json ;;
  "ls --json") cat {t}/ls.json ;;
  "meta get") cat {t}/meta.json ;;
  "window go") echo "{{\\"address\\": \\"$3\\"}}" > {t}/active.json ;;
  "browser --"|"browser ") : ;;
esac
""",
            bin=True,
        )
        self.script(
            "hyprctl",
            f"""
[ -f {t}/no-hypr ] && exit 1
case "$1" in clients) cat {t}/clients.json ;; activewindow) cat {t}/active.json ;; esac
""",
            bin=True,
        )
        self.script("omarchy-cmd-default-browser", f"cat {t}/default", bin=True)
        self.script(
            "omarchy-notification-send", f'echo "$*" >> {t}/notes', bin=True
        )
        self.script(
            "omarchy-launch-browser", f'echo "$*" >> {t}/omarchy-launched', bin=True
        )

    def script(self, name, body, bin=False):
        path = os.path.join(self.bin if bin else self.tmp.name, name)
        self.write(path, "#!/bin/sh\n" + body + "\n")
        os.chmod(path, 0o755)
        return path

    def write(self, path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)

    def json(self, name, value):
        self.write(os.path.join(self.tmp.name, name + ".json"), json.dumps(value))

    def read(self, name):
        try:
            with open(os.path.join(self.tmp.name, name)) as f:
                return f.read()
        except OSError:
            return ""

    def local_state(self, profiles):
        cache = {k: {"name": n, "user_name": ""} for k, n in profiles.items()}
        self.write(
            os.path.join(self.config, "google-chrome/Local State"),
            json.dumps({"profile": {"info_cache": cache}}),
        )

    def chrome_process(self, pid, sessions):
        """A Chrome process with a session file open for each profile."""
        fds = os.path.join(self.fd, str(pid), "fd")
        os.makedirs(fds)
        for n, (folder, data) in enumerate(sessions.items()):
            path = os.path.join(self.config, "google-chrome", folder, "Sessions", "Session_1")
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data)
            os.symlink(path, os.path.join(fds, str(n + 3)))

    def window(self, address, pid, title, cls="google-chrome", **extra):
        return dict(
            {"address": address, "pid": pid, "class": cls, "title": title,
             "floating": False, "workspace": {"name": "s1:1"}, "focusHistoryID": 1},
            **extra,
        )

    def set_windows(self, *clients, mine=True):
        """The browser's windows, all in s1, and the caller (this test's
        process) as an app window in s1 too."""
        app = self.window("0xa", os.getpid(), "chat", cls="chat", focusHistoryID=0)
        everything = list(clients) + ([app] if mine else [])
        self.json("clients", everything)
        self.json(
            "windows",
            {"windows": [{"address": c["address"], "space": "s1"} for c in everything]},
        )

    def run(self, *args):
        env = {
            "HOME": self.home,
            "PATH": self.bin,
            "XDG_CONFIG_HOME": self.config,
            "XDG_DATA_HOME": self.data,
            "XDG_STATE_HOME": os.path.join(self.home, ".local/state"),
            "XDG_DATA_DIRS": os.path.join(self.tmp.name, "nosystem"),
            "SPACE_OPEN_LINK_FD_ROOT": self.fd,
            "SPACE_ID": "stale",
        }
        return subprocess.run(
            [sys.executable, "-I", SCRIPT, *args],
            env=env, capture_output=True, text=True, timeout=30,
        )

    def chrome_args(self, count=1):
        for _ in range(100):
            lines = [l for l in self.read("chrome-args").splitlines() if l]
            if len(lines) >= count:
                return lines
            time.sleep(0.05)
        return []

    def close(self):
        self.tmp.cleanup()


class Base(unittest.TestCase):
    def setUp(self):
        self.env = Env()
        self.addCleanup(self.env.close)


class Sessions(unittest.TestCase):
    def test_reads_the_titles_of_regular_windows(self):
        data = session((1, ["A", "B"]), (2, ["C"]))
        self.assertEqual(sol.snss_titles(data), ["A", "C"])
        # One cut short is still being written.
        self.assertEqual(sol.snss_titles(data[:-3])[:1], ["A"])
        self.assertEqual(sol.snss_titles(b"SNSS\x02\0\0\0xxxx"), [])

    def test_a_title_tells_a_profile_only_when_exact_and_alone(self):
        known = ([("google-chrome", "Default"), ("google-chrome", "Profile 3")],
                 [(("google-chrome", "Default"), "Docs"), (("google-chrome", "Profile 3"), "Mail"),
                  (("google-chrome", "Default"), "Same"), (("google-chrome", "Profile 3"), "Same")])
        of = lambda title, same=1: sol.profile_of(known, "google-chrome", title, same)
        self.assertEqual(of("Docs - Google Chrome"), ("google-chrome", "Default"))
        self.assertIsNone(of("Same - Google Chrome"))
        self.assertIsNone(of("Docs - Google Chrome", same=2))
        self.assertIsNone(of("Docs and more - Google Chrome"))
        self.assertIsNone(of("New Tab - Google Chrome"))
        self.assertIsNone(of("Docs - Google Chrome - Work"))


class Links(Base):
    def test_a_sure_window_takes_the_link_as_a_tab(self):
        e = self.env
        e.chrome_process(4242, {"Default": session((1, ["Docs"]))})
        e.set_windows(e.window("0xb", 4242, "Docs - Google Chrome"))
        r = e.run("--", "https://example.com/a")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(e.chrome_args(), ["--profile-directory=Default https://example.com/a"])
        self.assertIn("window go 0xb", e.read("calls"))

    def test_no_sure_window_leaves_it_to_space_browser_in_the_callers_space(self):
        e = self.env
        # "Docs" is in two profiles: it tells nothing.
        e.chrome_process(4242, {"Default": session((1, ["Docs"])), "Profile 3": session((1, ["Docs"]))})
        e.set_windows(e.window("0xb", 4242, "Docs - Google Chrome"))
        r = e.run("--", "https://example.com/a")
        self.assertEqual(r.returncode, 0, r.stderr)
        time.sleep(0.2)
        self.assertEqual(e.read("chrome-args"), "")
        self.assertIn("space browser -- https://example.com/a SPACE_ID=s1", e.read("calls"))

    def test_a_space_profile_beats_the_one_for_all_and_gets_a_window(self):
        e = self.env
        e.local_state({"Default": "Alex", "Profile 3": "Work", "Profile 5": "Fun"})
        e.write(
            os.path.join(e.config, "omarchy-spaces/config.toml"),
            '[browser]\nprofile = "Profile 5"\nprofile_browser = "google-chrome"\n',
        )
        # Only a Default window is sure; the space's profile is Profile 3.
        e.chrome_process(4242, {"Default": session((1, ["Docs"]))})
        e.set_windows(e.window("0xb", 4242, "Docs - Google Chrome"))
        e.json("meta", {"browser.profile": "Profile 3", "browser.profile_browser": "google-chrome"})
        r = e.run("https://example.com/")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(
            e.chrome_args(), ["--profile-directory=Profile 3 --new-window https://example.com/"]
        )
        self.assertNotIn("window go", e.read("calls"))

    def test_the_profile_for_all_is_used_when_the_space_has_none(self):
        e = self.env
        e.local_state({"Default": "Alex", "Profile 5": "Fun"})
        e.write(os.path.join(e.config, "omarchy-spaces/config.toml"), '[browser]\nprofile = "Profile 5"\n')
        e.set_windows()
        r = e.run("https://example.com/")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(
            e.chrome_args(), ["--profile-directory=Profile 5 --new-window https://example.com/"]
        )

    def test_a_profile_for_another_browser_is_ignored(self):
        e = self.env
        e.local_state({"Default": "Alex", "Profile 3": "Work"})
        e.set_windows()
        e.json("meta", {"browser.profile": "Profile 3", "browser.profile_browser": "brave-browser"})
        r = e.run("https://example.com/")
        self.assertEqual(r.returncode, 0, r.stderr)
        time.sleep(0.2)
        self.assertEqual(e.read("chrome-args"), "")
        self.assertIn("space browser -- https://example.com/", e.read("calls"))

    def test_a_profile_that_is_gone_is_said_once(self):
        e = self.env
        e.local_state({"Default": "Alex"})
        e.set_windows()
        e.json("meta", {"browser.profile": "Profile 9", "browser.profile_browser": "google-chrome"})
        e.run("https://example.com/")
        e.run("https://example.com/")
        notes = e.read("notes")
        self.assertEqual(notes.count("A browser profile is gone"), 1, notes)
        self.assertIn("Profile 9", notes)
        # It opens the automatic way, both times.
        self.assertEqual(e.read("calls").count("space browser -- https://example.com/"), 2)

    def test_a_link_with_no_hyprland_opens_with_omarchys_browser(self):
        e = self.env
        e.write(os.path.join(e.tmp.name, "no-hypr"), "")
        r = e.run("--", "https://example.com/")
        self.assertEqual(r.returncode, 0, r.stderr)
        for _ in range(100):
            if e.read("omarchy-launched"):
                break
            time.sleep(0.05)
        self.assertIn("https://example.com/", e.read("omarchy-launched"))

    def test_a_link_is_never_handed_to_a_browser_that_hands_it_back(self):
        e = self.env
        e.write(os.path.join(e.tmp.name, "no-hypr"), "")
        e.write(os.path.join(e.tmp.name, "default"), "omarchy-browser.desktop\n")
        r = e.run("--", "https://example.com/")
        self.assertEqual(r.returncode, 1)
        self.assertIn("hand the link back", e.read("notes"))
        self.assertEqual(e.read("omarchy-launched"), "")

    def test_an_option_is_not_a_link(self):
        r = self.env.run("--", "--gpu-launcher=sh")
        self.assertEqual(r.returncode, 1)
        self.assertIn("isn't a link", self.env.read("notes"))

    def test_the_callers_space_is_that_of_its_window_not_where_you_are(self):
        e = self.env
        e.chrome_process(4242, {"Default": session((1, ["Docs"]))})
        e.set_windows(e.window("0xb", 4242, "Docs - Google Chrome"))
        # The chat app (this process) is in s2, and has the browser's window in s1.
        windows = json.loads(e.read("windows.json"))
        for w in windows["windows"]:
            if w["address"] == "0xa":
                w["space"] = "s2"
        e.json("windows", windows)
        e.json("current", {"space": "s1"})
        e.json("ls", {"spaces": [{"id": "s2", "folder": e.home}]})
        e.run("https://example.com/")
        # s2 has no browser window: left to `space browser`, in s2.
        self.assertIn("space browser -- https://example.com/ SPACE_ID=s2", e.read("calls"))


class Ancestry(Base):
    def test_space_is_asked_from_outside_the_callers_ancestry(self):
        e = self.env
        # No window of the caller's own to go by, and no browser window:
        # `space current` and `space browser` are asked, and must not have
        # this app, nor the script, above them: a terminal up there would
        # tell the space the app was started in, not the one it is in.
        e.json("clients", [])
        e.json("windows", {"windows": []})
        e.json("current", {"space": "s2"})
        e.json("ls", {"spaces": [{"id": "s2", "folder": e.home}]})
        r = e.run("https://example.com/")
        self.assertEqual(r.returncode, 0, r.stderr)
        calls = e.read("calls")
        self.assertIn("space browser -- https://example.com/ SPACE_ID=s2", calls)
        chains = [l for l in e.read("calls-chain").splitlines() if l]
        self.assertEqual(len(chains), 2, chains)
        for line in chains:
            pids = [int(p) for p in line.split(":", 1)[1].split()]
            self.assertNotIn(os.getpid(), pids, line)
        # `space current` ran with the stale SPACE_ID taken off.
        self.assertIn("space current --json SPACE_ID=\n", calls)


class Hook(Base):
    def test_hooking_replaces_omarchys_entry_and_unhooking_puts_it_back_exactly(self):
        e = self.env
        entry = os.path.join(e.data, "applications/omarchy-browser.desktop")
        e.write(entry, "[Desktop Entry]\nExec=omarchy-launch-browser %U\n")
        r = e.run("--hook")
        self.assertEqual(r.returncode, 0, r.stderr)
        text = slurp(entry)
        self.assertIn(os.path.join("bin", "space-open-link") + " -- %u\n", text)
        self.assertIn(sol.MARK, text)
        orig = os.path.join(e.state, sol.KEPT)
        self.assertEqual(slurp(orig), "[Desktop Entry]\nExec=omarchy-launch-browser %U\n")
        # Again, and over an entry written by the Rust `space browser --hook`.
        e.run("--hook")
        self.assertEqual(slurp(orig), "[Desktop Entry]\nExec=omarchy-launch-browser %U\n")
        e.write(entry, "[Desktop Entry]\nExec=/h/space browser -- %u\n" + sol.MARK + "\n")
        e.run("--hook")
        self.assertEqual(slurp(orig), "[Desktop Entry]\nExec=omarchy-launch-browser %U\n")
        r = e.run("--unhook")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(slurp(entry), "[Desktop Entry]\nExec=omarchy-launch-browser %U\n")
        self.assertFalse(os.path.exists(orig))
        self.assertIn("isn't Spaces'", e.run("--unhook").stdout)

    def test_with_no_entry_before_unhook_removes_it(self):
        e = self.env
        entry = os.path.join(e.data, "applications/omarchy-browser.desktop")
        e.run("--hook")
        self.assertTrue(os.path.exists(entry))
        self.assertTrue(os.path.exists(os.path.join(e.state, sol.NONE)))
        e.run("--unhook")
        self.assertFalse(os.path.exists(entry))

    def test_with_nothing_kept_unhook_takes_omarchys_own_from_the_system(self):
        e = self.env
        entry = os.path.join(e.data, "applications/omarchy-browser.desktop")
        e.write(entry, sol.MARK + "\n")
        system = os.path.join(e.tmp.name, "omarchy")
        e.write(os.path.join(system, "applications/omarchy-browser.desktop"), "own\n")
        os.environ["OMARCHY_PATH"] = system
        self.addCleanup(os.environ.pop, "OMARCHY_PATH", None)
        sol.unhook_in(entry, e.state, system)
        self.assertEqual(slurp(entry), "own\n")


class Writing(unittest.TestCase):
    def test_a_file_is_written_through_a_temp_file_of_its_own_and_none_is_left(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "browser-profile-missing")
            # A temp file of the old fixed name, as a second process might
            # hold open, is not touched by a write.
            stale = path + ".tmp"
            with open(stale, "w") as f:
                f.write("theirs")
            sol.write_atomic(path, "a\nb")
            self.assertEqual(slurp(path), "a\nb")
            self.assertEqual(slurp(stale), "theirs")
            self.assertEqual(sorted(os.listdir(folder)), sorted([os.path.basename(stale), os.path.basename(path)]))
            self.assertEqual(os.stat(path).st_mode & 0o777, 0o600, "a new state file is private")

    def test_an_existing_files_mode_is_kept(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "entry")
            with open(path, "w") as f:
                f.write("old")
            os.chmod(path, 0o640)
            sol.write_atomic(path, "new")
            self.assertEqual(slurp(path), "new")
            self.assertEqual(os.stat(path).st_mode & 0o777, 0o640)
            fresh = os.path.join(folder, "fresh")
            sol.write_atomic(fresh, "x", 0o644)
            self.assertEqual(os.stat(fresh).st_mode & 0o777, 0o644)

    def test_clearing_a_marker_rewrites_the_file_without_truncating_it_in_place(self):
        with tempfile.TemporaryDirectory() as folder:
            old = sol.state_dir
            sol.state_dir = lambda: folder
            try:
                path = os.path.join(folder, "browser-profile-missing")
                with open(path, "w") as f:
                    f.write("unreadable:chromium\nProfile 9")
                held = os.stat(path).st_ino
                sol.clear_unreadable("chromium")
                self.assertEqual(slurp(path), "Profile 9")
                self.assertNotEqual(os.stat(path).st_ino, held, "a new file replaced it")
            finally:
                sol.state_dir = old


class Profiles(Base):
    def test_lists_the_default_browsers_profiles(self):
        e = self.env
        e.local_state({"Profile 10": "Sam", "Default": "Alex", "Profile 3": "Work", "Profile 5": "Work"})
        out = json.loads(e.run("--profiles").stdout)
        self.assertEqual(out["browser"], "google-chrome")
        self.assertEqual(
            [p["folder"] for p in out["profiles"]],
            ["Default", "Profile 3", "Profile 5", "Profile 10"],
        )
        labels = {p["folder"]: p["label"] for p in out["profiles"]}
        self.assertEqual(labels["Profile 3"], "Work (Profile 3)")

    def test_open_profile_launches_new_window_in_current_space_folder(self):
        e = self.env
        e.local_state({"Default": "Jas", "Profile 2": "Mike"})
        space_dir = os.path.join(e.tmp.name, "openbot")
        os.makedirs(space_dir)
        e.json("ls", {"spaces": [{"id": "s1", "folder": space_dir}]})
        pwd_chrome = e.script("pwd-chrome", f'printf "%s\\n" "$PWD|$*" >> {e.chrome_log}')
        e.write(
            os.path.join(e.data, "applications/google-chrome.desktop"),
            f"[Desktop Entry]\nExec={pwd_chrome} %U\n",
        )
        r = e.run("--open-profile", "Profile 2")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(
            e.chrome_args(),
            [f"{space_dir}|--profile-directory=Profile 2 --new-window"],
        )

    def test_open_profile_rejects_unknown_folder(self):
        e = self.env
        e.local_state({"Default": "Jas"})
        r = e.run("--open-profile", "Profile 99")
        self.assertEqual(r.returncode, 1)
        self.assertEqual(e.read("chrome-args"), "")
        self.assertIn("Profile 99", e.read("notes"))

    def test_new_window_for_address_resolves_profile_including_unique_new_tab(self):
        e = self.env
        e.local_state({"Default": "Jas", "Profile 2": "Mike"})
        e.chrome_process(
            4242,
            {
                "Default": session((1, ["OpenBot"])),
                "Profile 2": session((2, ["New Tab"])),
            },
        )
        e.set_windows(
            e.window("0x11", 4242, "OpenBot - Google Chrome", workspace={"name": "s1:1"}),
            e.window("0x22", 4242, "New Tab - Google Chrome", cls="Google-Chrome", workspace={"name": "s2:1"}),
            mine=False,
        )
        dry = e.run("--new-window-for-address", "0X22", "--dry-run")
        self.assertEqual(dry.returncode, 0, dry.stderr)
        self.assertEqual(json.loads(dry.stdout), {"browser": "google-chrome", "folder": "Profile 2"})
        r = e.run("--new-window-for-address", "22")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(e.chrome_args(), ["--profile-directory=Profile 2 --new-window"])

    def test_new_window_for_address_falls_back_to_picker_when_ambiguous(self):
        e = self.env
        e.local_state({"Default": "Jas", "Profile 2": "Mike"})
        e.chrome_process(
            4242,
            {
                "Default": session((1, ["New Tab"])),
                "Profile 2": session((2, ["New Tab"])),
            },
        )
        e.set_windows(
            e.window("0x11", 4242, "New Tab - Google Chrome", workspace={"name": "s1:1"}),
            e.window("0x22", 4242, "New Tab - Google Chrome", workspace={"name": "s2:1"}),
            mine=False,
        )
        e.script("omarchy-shell", f'echo "$*" >> {e.tmp.name}/shell-calls', bin=True)
        dry = e.run("--new-window-for-address", "0x22", "--dry-run")
        self.assertEqual(dry.returncode, 1)
        self.assertEqual(json.loads(dry.stdout), {"browser": None, "folder": None})
        r = e.run("--new-window-for-address", "0x22", "--fallback-picker")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(e.read("chrome-args"), "")
        self.assertEqual(
            e.read("shell-calls").strip(),
            "shell call com.t4t5.spaces openBrowserProfile",
        )


if __name__ == "__main__":
    unittest.main()
