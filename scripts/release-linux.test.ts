import { expect, test } from "bun:test";
import { linuxManifest } from "./release-linux";
import { mergeManifests } from "./release-manifest";

test("Linux publishes one signed AppImage for stable and alpha releases", () => {
  for (const version of ["0.1.0-alpha.9", "0.1.0"]) {
    const manifest = linuxManifest(version, "appimage-signature\n");

    expect(Object.keys(manifest.platforms)).toEqual(["linux-x86_64-appimage"]);
    expect(manifest.platforms["linux-x86_64-appimage"].url).toEndWith(
      `Planche_${version}_x86_64.AppImage`,
    );
    expect(manifest.platforms["linux-x86_64-appimage"].signature).toBe("appimage-signature");
  }
  expect(() => linuxManifest("../0.1.0", "signed")).toThrow();
  expect(() => linuxManifest("0.1.0", "")).toThrow();
});

test("merging preserves other platforms and permits an identical retry", () => {
  const linux = { ...linuxManifest("0.1.0", "signed"), commit: "same" };
  const mac = {
    ...linux,
    notes: "Mac release notes",
    platforms: {
      "darwin-aarch64": {
        url: "https://github.com/HorebZ/Planche/releases/download/v0.1.0/mac.app.tar.gz",
        signature: "mac",
      },
    },
  };

  const merged = mergeManifests(mac, linux);

  expect(Object.keys(merged.platforms)).toHaveLength(2);
  expect(merged.notes).toBe(mac.notes);
  expect(mergeManifests(merged, linux)).toEqual(merged);
  expect(() => mergeManifests(mac, { ...linux, commit: "different" })).toThrow();
  expect(() => mergeManifests(merged, linuxManifest("0.1.0", "changed"))).toThrow();
  expect(() => mergeManifests(merged, linuxManifest("0.1.0-alpha.9", "signed"))).toThrow();
});
