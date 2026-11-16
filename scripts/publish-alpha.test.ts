import { expect, test } from "bun:test";
import { chmod, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { releaseManifest } from "./release-alpha";
import { linuxManifest } from "./release-linux";

test.each(["linux", "aarch64", "x86_64"])(
  "publishing %s validates installers and resumes safely",
  async (platform) => {
    const directory = await mkdtemp(join(tmpdir(), "planche-publish-test-"));
    const bin = join(directory, "bin");
    const output = join(directory, "output");
    const version = (
      await Bun.file(resolve(import.meta.dir, "../app/src-tauri/tauri.conf.json")).json()
    ).version;
    const manifest =
      platform === "linux"
        ? linuxManifest(version, "appimage-sig")
        : releaseManifest(version, platform, "mac-sig", "Mac release notes");
    await mkdir(bin);
    await mkdir(output);
    await writeFile(
      join(output, "build.json"),
      JSON.stringify({ version, commit: "commit", dirty: false }),
    );
    await writeFile(join(output, "latest.json"), JSON.stringify(manifest));
    for (const asset of Object.values(manifest.platforms)) {
      const name = basename(new URL(asset.url).pathname);
      await writeFile(join(output, name), "package bytes");
      await writeFile(join(output, `${name}.sig`), asset.signature);
    }
    await writeFile(
      join(bin, "git"),
      '#!/bin/sh\nif [ "$1" = "rev-parse" ]; then echo commit; fi\n',
    );
    await writeFile(join(bin, "bun"), "#!/bin/sh\nexit 0\n");
    await writeFile(
      join(bin, "gh"),
      `#!/usr/bin/python3
import json,os,sys,shutil
from pathlib import Path
root=Path(os.environ['PLANCHE_PUBLISH_TEST'])
path=root/'state.json'
state=json.loads(path.read_text()) if path.exists() else {'tag':False,'releases':{},'calls':[]}
args=sys.argv[1:]
if '--repo' in args: args=args[:args.index('--repo')]
state['calls'].append(args)
def value(flag): return args[args.index(flag)+1]
def done(output='',code=0):
 path.write_text(json.dumps(state))
 print(output,file=sys.stderr if code else sys.stdout)
 sys.exit(code)
if args[0]=='api':
 endpoint=next((a for a in args if a.startswith('repos/')), '')
 if '/git/ref/tags/' in endpoint: done('{}' if state['tag'] else 'HTTP 404',0 if state['tag'] else 1)
 if '/commits/' in endpoint: done('commit' if state['tag'] else 'HTTP 404',0 if state['tag'] else 1)
 if endpoint.endswith('/git/refs'):
  state['tag']=True
  done('{}')
 if '/releases/tags/' in endpoint:
  tag=endpoint.split('/tags/')[1]
  release=state['releases'].get(tag)
  done(json.dumps(release) if release and not release['draft'] else 'HTTP 404',0 if release and not release['draft'] else 1)
 if endpoint.endswith('/releases?per_page=100'): done(json.dumps(list(state['releases'].values())))
if args[0]=='release':
 action,tag=args[1:3]
 if action=='create':
  assert state['tag'], 'tag must precede draft'
  state['releases'][tag]={'tag_name':tag,'draft':'--draft' in args,'assets':[]}
  (root/tag).mkdir(exist_ok=True)
 elif action=='upload':
  src=Path(args[3]); target=root/tag/src.name
  if tag in ('alpha','stable'):
   version_tag='v'+json.loads(src.read_text())['version']
   assert not state['releases'][version_tag]['draft'], 'feed must reference a published release'
  assert not target.exists() or '--clobber' in args, 'immutable asset overwritten'
  shutil.copyfile(src,target)
  if not any(a['name']==src.name for a in state['releases'][tag]['assets']): state['releases'][tag]['assets'].append({'name':src.name})
 elif action=='download': shutil.copyfile(root/tag/value('--pattern'),Path(value('--dir'))/value('--pattern'))
 elif action=='edit':
  assert (root/tag/'latest.json').exists(), 'manifest must precede publication'
  if not state.get('publication_failed'):
   state['publication_failed']=True
   done('simulated publication failure',1)
  state['releases'][tag]['draft']=False
 else: done('unexpected action',1)
 done()
done('unexpected command',1)
`,
    );
    for (const command of ["gh", "git", "bun"]) {
      await chmod(join(bin, command), 0o755);
    }

    try {
      if (platform !== "linux") {
        await writeFile(join(output, "unrelated.dmg"), "unrelated installer");

        const result = Bun.spawnSync(
          [process.execPath, resolve(import.meta.dir, "publish-alpha.ts"), output],
          {
            env: {
              ...process.env,
              PATH: `${bin}:${process.env.PATH}`,
              PLANCHE_PUBLISH_TEST: directory,
            },
          },
        );

        expect(result.exitCode).not.toBe(0);
        expect(result.stderr.toString()).toContain("Missing macOS installer");
        expect(await Bun.file(join(directory, "state.json")).exists()).toBe(false);
        await rm(join(output, "unrelated.dmg"));
        await writeFile(join(output, `Planche_${version}_${platform}.dmg`), "installer bytes");
      }

      for (let attempt = 0; attempt < 3; attempt += 1) {
        const result = Bun.spawnSync(
          [process.execPath, resolve(import.meta.dir, "publish-alpha.ts"), output],
          {
            env: {
              ...process.env,
              PATH: `${bin}:${process.env.PATH}`,
              PLANCHE_PUBLISH_TEST: directory,
            },
          },
        );
        if (attempt === 0) {
          expect(result.exitCode).not.toBe(0);
          expect(result.stderr.toString()).toContain("simulated publication failure");
          expect(await Bun.file(join(directory, "alpha/latest.json")).exists()).toBe(false);
          continue;
        }
        expect(result.stderr.toString()).toBe("");
        expect(result.exitCode).toBe(0);
      }
      const state = JSON.parse(await readFile(join(directory, "state.json"), "utf8"));
      expect(state.releases[`v${version}`].draft).toBe(false);
      expect(
        state.calls.filter(
          (args: string[]) =>
            args[0] === "release" &&
            args[1] === "upload" &&
            /\.(AppImage|app\.tar\.gz)$/.test(args[3]),
        ),
      ).toHaveLength(1);
      expect(
        JSON.parse(await readFile(join(directory, "alpha/latest.json"), "utf8")).platforms,
      ).toEqual(manifest.platforms);
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  },
);
