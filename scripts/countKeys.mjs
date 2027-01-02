import { readFileSync } from "fs";

const content = readFileSync("src/darkcordplugins/autoTranslateDarkcord/index.ts", "utf8");
const matches = content.match(/"en":/g) || [];
console.log(`Total valid translated keys in autoTranslateDarkcord: ${matches.length}`);
