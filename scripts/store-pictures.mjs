// Makes the pictures for the App Store, for an iPhone and a Mac, in each language of assets/store.
// With the pictures of the iPhone comes the wide one for the head of the store page and the search results.
// It needs macOS with Xcode, a simulator of the iPhone 16 Pro Max, and Chrome, and opens windows on the screen.
//
//     node scripts/store-pictures.mjs folder [phone|mac|all] [language ...]
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [folder, kinds = "all", ...chosen] = process.argv.slice(2);
if (!folder) throw new Error("Usage: node scripts/store-pictures.mjs folder [phone|mac|all] [language ...]");
const out = resolve(folder);
process.chdir(fileURLToPath(new URL("..", import.meta.url)));
const all = readdirSync("assets/store").map((file) => file.replace(".json", ""));
const languages = chosen.length ? chosen : all;
const texts = Object.fromEntries(languages.map((l) => [l, JSON.parse(readFileSync(`assets/store/${l}.json`, "utf8"))]));
const work = mkdtempSync(join(tmpdir(), "midmari-store-"));
const run = (name, ...args) => execFileSync(name, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));
// The belt of the sample treadmill needs some seconds until it has its speed.
const wait = (screen) => sleep(screen === "treadmill" ? 15 : 3.4);

// Each screen with the scene behind its frame. A Mac shows its scenes beside a dark window, so it shows one in use.
const SCREENS = {
  work: "lanterns",
  day: "hills",
  training: "north",
  routine: "snow",
  treadmill: "autumn",
  scenes: "sea",
  stats: "train",
};

const words = (language) => {
  const file = join(work, `${language}.txt`);
  writeFileSync(file, Object.entries(texts[language].words).map((pair) => pair.join("=")).join("\n"));
  return file;
};
const data = () => mkdtempSync(join(work, "data-"));

async function phone() {
  const APP = "com.midmari.pictures";
  // The Swift part of the app is not in the example, so its functions do nothing here.
  const names = ["lasting_is_there", "lasting_show", "lasting_end", "open_page", "pick"];
  writeFileSync(join(work, "swift.c"), names.map((n) => `long midmari_${n}(void) { return 0; }\n`).join(""));
  run("xcrun", "-sdk", "iphonesimulator", "clang", "-target", "arm64-apple-ios17.0-simulator", "-c", join(work, "swift.c"), "-o", join(work, "swift.o"));
  process.env.IPHONEOS_DEPLOYMENT_TARGET = "17.0";
  run("cargo", "rustc", "--locked", "--quiet", "--release", "-p", "midmari", "--example", "store", "--target", "aarch64-apple-ios-sim", "--", "-C", `link-arg=${join(work, "swift.o")}`);
  const app = join(work, "Pictures.app");
  mkdirSync(app);
  copyFileSync("target/aarch64-apple-ios-sim/release/examples/store", join(app, "store"));
  const scene = { UISceneConfigurationName: "Slint", UISceneDelegateClassName: "SlintWindowSceneDelegate" };
  const info = {
    CFBundleIdentifier: APP,
    CFBundleExecutable: "store",
    CFBundleName: "Midmari",
    CFBundlePackageType: "APPL",
    CFBundleVersion: "1",
    CFBundleShortVersionString: "1",
    MinimumOSVersion: "17.0",
    UIDeviceFamily: [1],
    UILaunchScreen: {},
    UIApplicationSceneManifest: {
      UIApplicationSupportsMultipleScenes: false,
      UISceneConfigurations: { UIWindowSceneSessionRoleApplication: [scene] },
    },
  };
  writeFileSync(join(app, "Info.plist"), JSON.stringify(info));
  run("plutil", "-convert", "xml1", join(app, "Info.plist"));
  run("codesign", "--force", "--sign", "-", app);

  const devices = Object.values(JSON.parse(run("xcrun", "simctl", "list", "devices", "available", "--json")).devices).flat();
  const device = devices.find((d) => d.name === "iPhone 16 Pro Max");
  if (!device) throw new Error("Xcode has no simulator of the iPhone 16 Pro Max");
  const simctl = (command, ...args) => run("xcrun", "simctl", command, device.udid, ...args);
  const booted = device.state === "Booted";
  if (!booted) simctl("boot");
  try {
    simctl("bootstatus");
    simctl("install", app);
    // The time of the day in the example.
    simctl("status_bar", "override", "--time", "10:05", "--batteryState", "charged", "--batteryLevel", "100", "--wifiBars", "3", "--cellularBars", "4", "--operatorName", "");
    const show = (screen, language) => run("xcrun", "simctl", "launch", "--terminate-running-process", device.udid, APP, screen, language, words(language), data());
    // The first start in a simulator takes longer than the others.
    show("work", languages[0]);
    await sleep(15);
    for (const language of languages) {
      for (const screen of Object.keys(SCREENS)) {
        show(screen, language);
        await wait(screen);
        run("xcrun", "simctl", "io", device.udid, "screenshot", "--type=png", join(work, `phone-${language}-${screen}.png`));
      }
    }
    simctl("uninstall", APP);
  } finally {
    if (!booted) simctl("shutdown");
  }
}

async function mac() {
  run("cargo", "build", "--locked", "--quiet", "--release", "--example", "store");
  writeFileSync(
    join(work, "window.swift"),
    `import CoreGraphics
let pid = Int32(CommandLine.arguments[1])!
for w in CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]] where w["kCGWindowOwnerPID"] as! Int32 == pid {
  let size = w["kCGWindowBounds"] as! [String: Any]
  if size["Width"] as! Double == 1200 { print(w["kCGWindowNumber"]!) }
}`,
  );
  run("swiftc", join(work, "window.swift"), "-o", join(work, "window"));
  for (const language of languages) {
    const file = words(language);
    await Promise.all(
      Object.keys(SCREENS).map(async (name) => {
        const screen = name === "scenes" ? "study" : name;
        const app = spawn("target/release/examples/store", [screen, language, file, data(), "1200", "760"], { stdio: "ignore" });
        try {
          // The first start of a new build takes longer than the others.
          const find = () => run(join(work, "window"), String(app.pid)).trim().split("\n")[0];
          for (let tries = 0; !find(); tries++) {
            if (tries === 60) throw new Error(`The window of ${screen} in ${language} does not open`);
            await sleep(0.5);
          }
          await wait(screen);
          // A window opens close to a full second, when the last digit rolls.
          await sleep(0.45);
          const window = find();
          run("screencapture", "-x", "-o", `-l${window}`, join(work, `mac-${language}-${name}.png`));
        } finally {
          app.kill();
        }
      }),
    );
  }
}

const FONTS = { ar: "NotoKufiArabic", hi: "NotoSansDevanagari", zh: "NotoSansSC" };

function page(kind, language, screen) {
  const small = kind === "phone";
  const ui = `file://${process.cwd()}/crates/app/ui`;
  const scene = !small && screen === "scenes" ? "snow" : SCREENS[screen];
  const shape = scene === "hills" ? "" : small ? "-tall" : "-wide";
  const latin = !(language in FONTS);
  return `<!doctype html><html lang="${texts[language].locale}" dir="${language === "ar" ? "rtl" : "ltr"}"><style>
@font-face { font-family: Latin; src: url("${ui}/theme/UbuntuSans.ttf"); font-weight: 100 900 }
@font-face { font-family: Own; src: url("${ui}/theme/${FONTS[language] ?? "UbuntuSans"}.ttf"); font-weight: 100 900 }
* { margin: 0; box-sizing: border-box }
body { overflow: hidden; background: #211f35; color: #fff6e6; font-family: ${latin ? "" : "Own,"} Latin }
.scene { position: absolute; inset: -60px; background: url("${ui}/scenes/${scene}${shape}-dark.jpg") center/cover; filter: blur(15px) saturate(1.1) }
.veil { position: absolute; inset: 0; background: linear-gradient(#211f35e6, #211f3599 22%, #211f3540) }
h1 { position: absolute; inset-inline: 0; display: flex; align-items: center; justify-content: center; text-align: center; font-weight: 700; line-height: ${latin ? 1.12 : 1.3}; text-wrap: balance; word-break: keep-all;
  ${small ? "top: 110px; height: 370px; padding: 0 80px; font-size: 118px" : "top: 86px; height: 170px; padding: 0 160px; font-size: 104px"} }
.frame { position: absolute; left: 50%; translate: -50% 0; overflow: hidden;
  ${small ? "top: 540px; width: 1120px; border-radius: 150px; border: 14px solid #0f0e1a; box-shadow: 0 0 0 3px #6b6894, 0 60px 140px #0009" : "top: 292px; width: 2140px; border-radius: 24px; box-shadow: 0 50px 130px #000a"} }
img { display: block; width: 100% }
/* The title bar of a window in front. macOS dims the real one of each window behind another. */
.bar { position: absolute; inset: 0 0 auto 0; height: 57px; background: #262626; display: flex; align-items: center; gap: 15px; padding: 0 20px; direction: ltr; font: 600 24px Latin; color: #b9b9b9 }
.bar i { width: 23px; height: 23px; border-radius: 50%; background: #ff5f57 } .bar i + i { background: #febc2e } .bar i + i + i { background: #28c840; margin-right: 8px }
</style><div class="scene"></div><div class="veil"></div><h1><span>${texts[language].captions[screen]}</span></h1>
<div class="frame"><img src="file://${work}/${kind}-${language}-${screen}.png">${small ? "" : '<div class="bar"><i></i><i></i><i></i>Midmari</div>'}</div>`;
}

// The screens in the wide picture: how far the middle of each phone is from the middle of the picture, and its width.
const HEADER = { day: [-1950, 760], stats: [1950, 760], training: [-1070, 890], treadmill: [1070, 890], work: [0, 1040] };

// The store cuts the edges of the wide picture. The timer of the phone in the middle stands in the part that always stays.
function header(language) {
  const mockup = readFileSync("design/mockup.html", "utf8");
  const painters = mockup.slice(mockup.indexOf("/* the brushes that the painted scenes share"), mockup.indexOf("const lift=(H,calm)"));
  const phones = Object.entries(HEADER).map(([screen, [x, width]]) => {
    const left = 2622 + (language === "ar" ? -x : x) - width / 2;
    const top = 1475 - 0.452 * width * (2868 / 1320);
    return `<div class="frame" style="left:${left}px;top:${top}px;width:${width}px;border-radius:${width * 0.135}px"><img src="file://${work}/phone-${language}-${screen}.png"></div>`;
  });
  return `<!doctype html><meta charset="utf-8"><style>
* { margin: 0; box-sizing: border-box }
body { overflow: hidden; background: #211f35 }
canvas, img { display: block } img { width: 100% }
.veil { position: absolute; inset: 0; background: linear-gradient(#211f3540, #211f3566) }
.frame { position: absolute; overflow: hidden; border: 14px solid #0f0e1a; box-shadow: 0 0 0 4px #6b6894, 0 50px 150px #000b }
</style><canvas width="5244" height="2950"></canvas><script>
const TAU = Math.PI * 2;
${painters.replace("cx=W*(wide?.42:.5)", "cx=W/2")}
// The same numbers each time, so the picture is the same each time.
let seed = 5;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const g = document.querySelector("canvas").getContext("2d");
g.translate(0, -420);
lanterns(g, random, 5244, 3850, false);
</script><div class="veil"></div>${phones.join("")}`;
}

// Without pictures, it only measures the captions, which takes seconds and not minutes.
async function frames(kind, pictures) {
  const [width, height] = { phone: [1320, 2868], mac: [2880, 1800], header: [5244, 2950] }[kind];
  const chrome = spawn("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", ["--headless=new", "--remote-debugging-port=0", "--allow-file-access-from-files", `--user-data-dir=${join(work, "chrome")}`, "--no-first-run"]);
  try {
    const address = await new Promise((found) => {
      let text = "";
      chrome.stderr.on("data", (part) => {
        const match = (text += part).match(/ws:\/\/\S+/);
        if (match) found(match[0]);
      });
    });
    const socket = new WebSocket(address);
    await new Promise((open) => (socket.onopen = open));
    const open = new Map();
    let last = 0;
    let loaded = () => {};
    socket.onmessage = ({ data }) => {
      const { id, method, result, error } = JSON.parse(data);
      if (method === "Page.loadEventFired") loaded();
      if (!id) return;
      const [done, fail] = open.get(id);
      open.delete(id);
      error ? fail(new Error(error.message)) : done(result);
    };
    const send = (method, params, sessionId) =>
      new Promise((...ends) => {
        setTimeout(ends[1], 30_000, new Error(`Chrome gives no answer to ${method}`)).unref();
        open.set(++last, ends);
        socket.send(JSON.stringify({ id: last, method, params, sessionId }));
      });
    const { targetId } = await send("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
    await send("Page.enable", {}, sessionId);
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
    const images = pictures ? "...[...document.images].map((i) => i.decode())" : "";
    const ready = `Promise.all([document.fonts.ready, ${images}]).then(() => {
      if (!document.querySelector("h1")) return true;
      const [text, box] = [document.querySelector("h1 span"), document.querySelector("h1")].map((e) => e.getBoundingClientRect());
      return text.height <= box.height && text.width <= innerWidth - 120 });`;
    const long = [];
    for (const language of languages) {
      const wide = kind === "header";
      const to = join(out, texts[language].locale, wide ? "phone" : kind);
      mkdirSync(to, { recursive: true });
      for (const [index, screen] of (wide ? ["header"] : Object.keys(SCREENS)).entries()) {
        const file = join(work, "page.html");
        writeFileSync(file, wide ? header(language) : page(kind, language, screen));
        // A question to a page that is about to change gets no answer, so the new page must be there first.
        const arrived = new Promise((done) => (loaded = done));
        await send("Page.navigate", { url: `file://${file}` }, sessionId);
        await arrived;
        const { result } = await send("Runtime.evaluate", { expression: ready, awaitPromise: true, returnByValue: true }, sessionId);
        if (result.value !== true) long.push(`${screen} in ${language}`);
        if (!pictures) continue;
        // The store takes the wide picture only as a PNG.
        const { data } = await send("Page.captureScreenshot", wide ? { format: "png" } : { format: "jpeg", quality: 93 }, sessionId);
        writeFileSync(join(to, wide ? "header.png" : `${index + 1}-${screen}.jpg`), Buffer.from(data, "base64"));
      }
    }
    if (long.length) throw new Error(`These captions do not fit on a ${kind} picture: ${long.join(", ")}`);
  } finally {
    chrome.kill();
    await new Promise((gone) => chrome.once("exit", gone));
  }
}

try {
  for (const [kind, take] of [["phone", phone], ["mac", mac]]) {
    if (kinds !== "all" && kinds !== kind) continue;
    await frames(kind, false);
    await take();
    await frames(kind, true);
    if (kind === "phone") await frames("header", true);
  }
} finally {
  rmSync(work, { recursive: true, force: true, maxRetries: 5 });
}
process.exit();
