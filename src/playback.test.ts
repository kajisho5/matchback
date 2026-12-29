import { afterEach, expect, it, vi } from "vitest";
import type { Channel } from "@tauri-apps/api/core";
import { Playback } from "./playback";
import { api } from "./api";

vi.mock("./api", () => ({ api: { play: vi.fn(), halt: vi.fn(), playing: vi.fn() } }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class {} }));

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

function player() {
  let next: FrameRequestCallback;
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => { next = callback; return 1; });
  vi.stubGlobal("cancelAnimationFrame", vi.fn());
  const start = vi.fn();
  const ctx = {
    currentTime: 0, resume: vi.fn(),
    createBuffer: () => ({ getChannelData: () => new Float32Array(1), duration: 1 / 48000 }),
    createBufferSource: () => ({ start, stop: vi.fn(), connect: vi.fn(), disconnect: vi.fn() }),
  };
  const show = vi.fn();
  const play = new Playback(ctx as unknown as AudioContext, { kind: "air" }, 0, 1, 30, [160, 90], show, vi.fn());
  const out: Channel<ArrayBuffer> = vi.mocked(api.play).mock.calls[0][4];
  const send = (side: number) => {
    const packet = new ArrayBuffer(side === 2 ? 17 : 9);
    const view = new DataView(packet);
    view.setUint8(0, side);
    view.setInt32(5, side === 2 ? 8 : -1, true);
    out.onmessage(packet);
  };
  send(0);
  send(1);
  return { play, show, start, send, tick: (ms: number) => { ctx.currentTime = ms / 1000; next(ms); } };
}

it("映像の後に届いた音声も冒頭から再生する", () => {
  const p = player();
  p.tick(0);
  expect(p.show).not.toHaveBeenCalled();
  p.send(2);
  p.tick(400);
  expect(p.start).toHaveBeenCalledOnce();
  expect(p.start.mock.calls[0]).toHaveLength(1);
  expect(p.start.mock.calls[0][0]).toBeGreaterThan(0.4);
  p.play.stop();
});

it("音声が届かないときも待ち続けない", () => {
  const p = player();
  p.tick(0);
  p.tick(2100);
  expect(p.show).toHaveBeenCalledOnce();
  p.play.stop();
});
