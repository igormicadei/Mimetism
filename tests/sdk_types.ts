import {
  Mimetism,
  type AppProcess,
  type PlaybackSignal,
  type ProfileRequest,
  type Recipe,
  type Timeline,
} from "mimetism";

export async function plan(client: Mimetism): Promise<Timeline> {
  const recipe: Recipe = {
    seed: (1n << 64n) - 1n,
    actions: [{
      action: "type_text", text: "Mimetism", mistakes: true,
      keyboard_layout: "abnt2", language: "pt-BR", mistake_characters: "letters",
    }],
  };
  const timeline = await client.plan(recipe);
  for (const event of timeline.events) {
    if (event.kind === "key" && event.key.mode === "scan") {
      const code: number = event.key.code;
      if (code === 0) throw new Error("Unexpected scan code");
    }
  }
  return timeline;
}

export async function profile(client: Mimetism): Promise<number> {
  const request: ProfileRequest = {
    action: "inspect", device: "mouse", model: { kind: "file", path: "profile.json" },
  };
  const result = await client.profile(request);
  if ("samples" in result) return result.samples;
  throw new Error("Expected profile information");
}

export function launch(client: Mimetism): AppProcess {
  return client.launchApp();
}

export async function play(client: Mimetism, timeline: Timeline, signal: PlaybackSignal) {
  return client.play(timeline, { windowTitle: "SDK type test", signal });
}
