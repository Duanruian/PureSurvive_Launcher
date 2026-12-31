const fs = require("fs"),
  mc = require("./mc.json"),
  fabric = require("./fabric.json"),
  { execFileSync } = require("child_process");
const bm = "https://bmclapi2.bangbang93.com",
  mod = "https://mod.mcimirror.top";
const files = [];
function add(path, url, hash) {
  if (!hash || !url.startsWith("https://")) throw Error(path);
  files.push({ path, url, hash });
}
for (const l of fabric.libraries) {
  const [g, a, v] = l.name.split(":"),
    p = `${g.replaceAll(".", "/")}/${a}/${v}/${a}-${v}.jar`;
  add(
    "libs/" + p,
    bm + "/maven/" + p,
    l.sha256 ??
      "d0c5a082e07410aaff9de7ab196aa6b4236002870f9ba3ad5c1260fcce5110ad",
  );
}
for (const l of mc.libraries) {
  if ((l.rules && l.rules[0].os.name != "windows") || l.name.endsWith("arm64"))
    continue;
  const a = l.downloads.artifact;
  add("libs/" + a.path, bm + "/maven/" + a.path, a.sha1);
}
add(
  "libs/client.jar",
  bm + new URL(mc.downloads.client.url).pathname,
  mc.downloads.client.sha1,
);
add(
  "assets/indexes/34.json",
  bm + new URL(mc.assetIndex.url).pathname,
  mc.assetIndex.sha1,
);
add(
  "agent.jar",
  bm + "/mirrors/authlib-injector/artifact/56/authlib-injector-1.2.8.jar",
  "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10",
);
add(
  "java.zip",
  "https://mirrors.tuna.tsinghua.edu.cn/Adoptium/25/jre/x64/windows/OpenJDK25U-jre_x64_windows_hotspot_25.0.5.1_2.zip",
  "3260a1b9899f30ac80d737daafc053042c525249f52d066101fbf81d78d73f25",
);
for (const id of [
  "fabric-api",
  "jei",
  "jade",
  "xaeros-minimap",
  "sodium",
  "appleskin",
  "iris",
  "complementary-reimagined",
]) {
  const shader = id === "complementary-reimagined";
  const v = JSON.parse(
    execFileSync("curl.exe", [
      "-fsSL",
      "--retry",
      "2",
      `${mod}/modrinth/v2/project/${id}/version?game_versions=%5B%2226.3%22%5D`,
    ]),
  ).find(
    (v) =>
      v.loaders.includes(shader ? "iris" : "fabric") &&
      v.game_versions.includes("26.3"),
  );
  const f = v.files.find((f) => f.primary);
  add(
    shader ? "shaderpacks/ComplementaryReimagined.zip" : `mods/${id}.jar`,
    mod + new URL(f.url).pathname,
    f.hashes.sha512,
  );
}
fs.writeFileSync("src-tauri/files.json", JSON.stringify(files, null, 2));
