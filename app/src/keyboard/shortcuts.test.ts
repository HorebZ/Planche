import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { board as boardFixture, column } from "@/ipc/_fixtures/board.fixtures";
import { draft } from "@/ipc/_fixtures/card.fixtures";
import { commandFor, keysOf, navigate, shortcutLabel, shortcuts } from "./shortcuts";

beforeEach(() => {
  vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)" });
});

afterEach(() => vi.unstubAllGlobals());

test("Linux uses Ctrl for commands and labels without intercepting Super or AltGr", () => {
  vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (X11; Linux x86_64)" });
  const key = (init: Partial<KeyboardEvent>) =>
    ({ metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...init }) as KeyboardEvent;

  expect(commandFor(key({ key: "k", ctrlKey: true }), "global")).toBe("palette.open");
  expect(commandFor(key({ key: "C", ctrlKey: true, shiftKey: true }), "board")).toBe(
    "card.copyLink",
  );
  expect(commandFor(key({ key: "k", metaKey: true }), "global")).toBeUndefined();
  expect(commandFor(key({ key: "k", ctrlKey: true, altKey: true }), "global")).toBeUndefined();
  expect(keysOf("Mod+Shift+c")).toEqual(["Ctrl", "Shift", "C"]);
  expect(shortcutLabel("palette.open")).toBe("Ctrl+K");
});

test("no two shortcuts share a key in one scope", () => {
  const seen = new Map<string, string>();

  for (const { key, scope, command } of shortcuts) {
    const id = `${scope} ${key}`;

    expect(seen.get(id), `${id} runs ${seen.get(id)} and ${command}`).toBeUndefined();

    seen.set(id, command);
  }
});

test("events resolve to the command of their scope", () => {
  const key = (init: Partial<KeyboardEvent>) =>
    ({ metaKey: false, shiftKey: false, ...init }) as KeyboardEvent;

  expect(commandFor(key({ key: "j" }), "board")).toBe("card.next");
  expect(commandFor(key({ key: "J", shiftKey: true }), "board")).toBeUndefined();
  expect(commandFor(key({ key: "ArrowRight", shiftKey: true }), "board")).toBe("card.moveNext");
  expect(commandFor(key({ key: "C", metaKey: true, shiftKey: true }), "board")).toBe(
    "card.copyLink",
  );
  expect(commandFor(key({ key: "?", shiftKey: true }), "global")).toBe("help.open");
  expect(commandFor(key({ key: "k", metaKey: true }), "global")).toBe("palette.open");
  expect(commandFor(key({ key: "3" }), "menu")).toBe("status.3");
  expect(commandFor(key({ key: "6" }), "menu")).toBe("status.6");
  expect(commandFor(key({ key: ",", metaKey: true }), "global")).toBe("settings.open");
  expect(commandFor(key({ key: "H", metaKey: true, shiftKey: true }), "sidebar")).toBe(
    "sidebar.hide",
  );
  expect(keysOf("Mod+Shift+c")).toEqual(["⌘", "⇧", "C"]);
});

const card = (id: string) => draft({ item_id: id, title: id });

/** Todo a b c, an empty In Progress, Done d. */
const board = boardFixture({
  columns: [
    column({ cards: [card("a"), card("b"), card("c")] }),
    column({ option_id: "progress", name: "In Progress" }),
    column({ option_id: "done", name: "Done", cards: [card("d")] }),
  ],
});

test("navigation stays in its column, keeps the nearest index, and skips empty columns", () => {
  expect(navigate(board, null, "next")).toBe("a");
  expect(navigate(board, "a", "next")).toBe("b");
  expect(navigate(board, "c", "next")).toBe("c");
  expect(navigate(board, "a", "prev")).toBe("a");
  expect(navigate(board, "c", "right")).toBe("d");
  expect(navigate(board, "d", "left")).toBe("a");
  expect(navigate(board, "d", "right")).toBe("d");
  expect(navigate(board, "gone", "left")).toBe("a");
});
