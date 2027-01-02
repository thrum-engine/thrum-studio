"""Check the rendered soundscape template in muted, headless Chrome.

Use a Python environment with Playwright, then pass the path to listen.html.
Optionally pass the comparison page from the quiet-door exercise as a second path.
No game runs here. All inputs are local files in the audition folder.
"""

import base64
import gzip
import re
import sys
import time
import wave
from pathlib import Path

from playwright.sync_api import sync_playwright


def verify_samples(path):
    html = path.read_text()
    tracks = sorted(path.parent.glob("*.wav"), key=lambda p: (p.stem != "mix", p.stem))
    copies = re.findall(r'id="pcm-\d+">([^<]+)</script>', html)
    assert len(copies) == len(tracks) == 8
    for copy, file in zip(copies, tracks):
        with wave.open(str(file), "rb") as wav:
            assert wav.getparams()[:3] == (2, 2, 48000)
            assert gzip.decompress(base64.b64decode(copy)) == wav.readframes(wav.getnframes())


def exercise(browser, path, embedded):
    page = browser.new_page(viewport={"width": 1440, "height": 900})
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("console", lambda m: errors.append(m.text[:160]) if m.type == "error" else None)
    if embedded:
        page.add_init_script("""
            window.starts = [];
            const original = AudioBufferSourceNode.prototype.start;
            AudioBufferSourceNode.prototype.start = function(...args) {
                starts.push([this.loop, this.loopStart, this.loopEnd, args[1]]);
                return original.apply(this,args);
            };
        """)
    else:
        page.add_init_script("window.DecompressionStream = undefined")
    page.goto(path.as_uri())
    read = page.evaluate

    def wait(expression):
        until = time.monotonic() + 10
        while time.monotonic() < until:
            if read(expression):
                return
            page.wait_for_timeout(20)
        raise AssertionError((expression, errors, page.locator("#error").inner_text()))

    wait("sound.readyState>=1")
    assert read("!!sound.setLoop") == embedded
    timeline = page.locator("#timeline")
    assert timeline.get_by_role("button").count() == 6
    assert timeline.locator("i").count() == read("data.tracks[0].events.length")
    page.click("#show-events")
    assert timeline.is_hidden()
    page.click("#show-events")
    door = timeline.get_by_role("button", name="Play next door event")
    hinge = door.locator("i").last
    hinge.click()
    wait("!sound.paused && sound.currentTime>4.22")
    assert read("sound.currentTime < 5.34")
    assert "live" in hinge.get_attribute("class")
    marked = page.locator("#bounds").inner_text()
    page.keyboard.press("Space")
    wait("sound.paused")
    assert page.locator("#bounds").inner_text() == marked
    page.click("#clear")
    page.click("#start")
    door.focus()
    page.keyboard.press("Enter")
    wait("!sound.paused")
    assert page.locator("#bounds").inner_text().startswith("3.94")
    page.click("#play")
    page.click("#clear")
    for width in (320, 390, 960, 1440):
        page.set_viewport_size({"width": width, "height": 900})
        page.click("summary")
        assert read("document.documentElement.scrollWidth <= innerWidth")
        page.click("summary")
    page.select_option("#source", label="Bell")
    wait("sound.readyState>=1")
    assert timeline.get_by_role("button").count() == 1
    events = page.locator("#events option").all_text_contents()
    assert len(events) == len(set(events)) == 5
    page.select_option("#events", "0")
    wait("!sound.paused && sound.currentTime>9.75")
    assert read("document.activeElement===document.querySelector('#grid')")
    page.click("#play")
    page.click("#clear")
    page.select_option("#source", label="Full mix")
    wait("sound.readyState>=1")
    page.evaluate("scrollTo(0,0)")
    grid = page.locator("#grid")
    box = grid.bounding_box()
    left, top = box["x"], box["y"] + 100
    page.mouse.move(left + box["width"] * 4.4 / 14, top)
    probe = page.locator("#at-time")
    assert "door · sounds/hinge" in probe.inner_text()
    page.mouse.move(left + box["width"] * 10 / 14, top)
    assert "bell · sounds/bronze ×3" in probe.inner_text()
    page.mouse.move(left + box["width"] * .01, top)
    assert probe.is_hidden()
    page.mouse.move(left + box["width"] * .64, top)
    page.mouse.down()
    page.mouse.move(left + box["width"] * .74, top, steps=10)
    page.mouse.up()
    page.click("#zoom")
    assert timeline.get_by_role("button", name="Play next door event").count() == 0
    assert timeline.get_by_role("button", name="Play next bell event").count() == 1
    grid.focus()
    assert page.locator("#needle").is_visible()
    page.keyboard.press("Shift+ArrowRight")
    assert read("getComputedStyle(document.querySelector('#grid')).zIndex==='auto'")
    page.keyboard.press("Space")
    wait("!sound.paused")
    if embedded:
        start = read("starts.at(-1)[3]")
        assert abs(start - 8.96) < .02, start
    page.click("#play")
    page.click("#repeat")
    page.click("#play")
    wait("!sound.paused")
    if embedded:
        count = read("starts.length")
        loop, first, last, _ = read("starts.at(-1)")
        assert loop and abs(last - first - .07) < .002, (first, last)
        page.wait_for_timeout(420)
        assert count == read("starts.length"), "The loop should stay on one audio node"
        assert first <= read("sound.currentTime") <= last
    page.click("#repeat")
    page.click("#clear")
    page.click("#play")
    for label in ("Air", "Steps", "Door", "Bell"):
        page.select_option("#source", label=label)
    wait("sound.readyState>=1")
    assert page.locator("#source option:checked").inner_text() == "Bell"
    page.locator("#tracks button").first.click()
    page.keyboard.press("Space")
    wait("sound.readyState>=1 && !sound.paused")
    page.wait_for_timeout(120)
    assert read("""Math.abs(parseFloat(document.documentElement.style.getPropertyValue('--pos'))
        - 100*sound.currentTime/duration)<1""")
    assert not errors, errors
    page.close()


def compare_door(browser, path):
    page = browser.new_page(viewport={"width": 390, "height": 844})
    page.goto(path.as_uri())
    first = page.locator(".cue").first
    assert "cue:door" in first.inner_text() and "1% → 75%" in first.inner_text()
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    first.click()
    page.keyboard.press("Space")
    page.select_option("#events", label=next(
        name for name in page.locator("#events option").all_text_contents() if "hinge" in name
    ))
    page.keyboard.press("b")
    assert page.evaluate("chosen===1 && document.activeElement.id==='grid'")
    page.click("#repeat")
    page.click("#zoom")
    bounds = page.locator("#bounds").inner_text()
    for key in ("a", "b", "a", "b"):
        page.keyboard.press(key)
        page.wait_for_timeout(120)
        assert page.evaluate("chosen") == int(key == "b")
        assert page.evaluate("!pending && !sound.paused && sound.currentTime>4 && sound.currentTime<5.6")
        assert page.locator("#bounds").inner_text() == bounds
        assert page.locator("#zoom").is_disabled()
    page.close()


if __name__ == "__main__":
    page_path = Path(sys.argv[1]).resolve()
    verify_samples(page_path)
    with sync_playwright() as playwright:
        chrome = playwright.chromium.launch(channel="chrome", headless=True, args=["--mute-audio"])
        for precise in (True, False):
            exercise(chrome, page_path, precise)
        if len(sys.argv) > 2:
            compare_door(chrome, Path(sys.argv[2]).resolve())
            print("Door comparison passed.")
        chrome.close()
    print("All eight tracks match their WAVs. Embedded and local WAV playback passed.")
