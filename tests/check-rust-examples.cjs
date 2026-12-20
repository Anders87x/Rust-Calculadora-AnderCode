// Ejecutar exclusivamente los ejemplos curados del repositorio, nunca código de visitantes.
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {spawnSync} = require("node:child_process");
const assert = require("node:assert/strict");
const topics = require("../web/laboratorio/lessons.json");
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "andercode-rust-"));
const clean = value => value.replace(/\r\n/g, "\n").trimEnd();
try {
    for (const lesson of topics.flatMap(t => t.lessons)) {
        const src = path.join(tmp, "main.rs");
        const bin = path.join(tmp, process.platform === "win32" ? "lesson.exe" : "lesson");
        fs.writeFileSync(src, lesson.code, "utf8");
        const compile = spawnSync("rustc", ["+stable", "--edition=2024", src, "-o", bin], {encoding:"utf8", timeout:30000});
        assert.equal(compile.status, 0, lesson.id + ": " + (compile.error || compile.stderr));
        const run = spawnSync(bin, [], {encoding:"utf8", timeout:5000});
        assert.equal(run.status, 0, lesson.id + ": " + (run.error || run.stderr));
        assert.equal(clean(run.stdout), lesson.expected, lesson.id);
        console.log("OK", lesson.id);
    }
} finally { fs.rmSync(tmp, {recursive:true, force:true}); }
