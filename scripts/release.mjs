// Publie une nouvelle version dans le bon ordre :
// version partout → commit → tag sur CE commit → push de main → push du tag (lance la release).
// Usage : npm run release -- 0.1.5
//         npm run release -- 0.1.5 "Titre du commit"
import { execFileSync, execSync } from "node:child_process";

const version = process.argv[2]?.replace(/^v/, "");
if (!version || !/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(version)) {
  console.error('Usage : npm run release -- X.Y.Z ["Titre du commit"]');
  process.exit(1);
}
const tag = `v${version}`;
// Message facultatif : tout ce qui suit la version (les guillemets sont conseillés).
// Titre du commit : « FlipDeck X.Y.Z », ou « FlipDeck X.Y.Z - message ».
const message = process.argv.slice(3).join(" ").trim();
const title = message ? `FlipDeck ${version} - ${message}` : `FlipDeck ${version}`;
const run = (cmd) => execSync(cmd, { stdio: "inherit" });
const out = (cmd) => execSync(cmd, { encoding: "utf8" }).trim();

if (out("git rev-parse --abbrev-ref HEAD") !== "main") {
  console.error("Place-toi sur la branche main avant de publier.");
  process.exit(1);
}
if (out(`git tag -l ${tag}`)) {
  console.error(`Le tag ${tag} existe déjà. Choisis une autre version.`);
  process.exit(1);
}

run(`node scripts/set-version.mjs ${version}`);
run("git add -A");
// execFileSync : le titre est passé tel quel à git (guillemets et accents compris).
execFileSync("git", ["commit", "-m", title], { stdio: "inherit" });
run(`git tag ${tag}`);
run("git push origin main");
run(`git push origin ${tag}`);
console.log(`\n${tag} envoyé : la release se construit dans l'onglet Actions du dépôt.`);
