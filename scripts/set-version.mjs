// Met la même version dans package.json, src-tauri/tauri.conf.json et src-tauri/Cargo.toml.
// Usage : npm run set-version -- 0.2.0
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2]?.replace(/^v/, "");
if (!version || !/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(version)) {
  console.error("Usage : npm run set-version -- X.Y.Z");
  process.exit(1);
}

const json = (path, edit) => {
  const data = JSON.parse(readFileSync(path, "utf8"));
  edit(data);
  writeFileSync(path, JSON.stringify(data, null, 2) + "\n");
};

json("package.json", (d) => (d.version = version));
json("src-tauri/tauri.conf.json", (d) => (d.version = version));

const cargo = readFileSync("src-tauri/Cargo.toml", "utf8");
writeFileSync("src-tauri/Cargo.toml", cargo.replace(/^version = ".*"$/m, `version = "${version}"`));

console.log(`Version ${version}. Pour publier :`);
console.log(`  git commit -am "FlipDeck ${version}"`);
console.log(`  git tag v${version}`);
console.log(`  git push && git push origin v${version}`);
