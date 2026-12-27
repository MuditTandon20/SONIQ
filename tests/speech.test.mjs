import assert from "node:assert/strict";
import { test } from "node:test";
import { weightsFor } from "../web/models.ts";
import { everydaySpelling, trimSilence } from "../web/speech.ts";

test("everyday spelling keeps capitals, punctuation and English words", () => {
  assert.equal(everydaySpelling("Mainne report ka draft bataana chaahie, vah kaam aaya."),
    "Maine report ka draft batana chahiye, woh kaam aaya.");
  assert.equal(everydaySpelling("Saare log jaana chaahte hain, bhaarat ki sarkaar ko bataaya."),
    "Saare log jaana chahte hain, bharat ki sarkar ko bataya.");
  for (const english of ["Please check the Excel sheet.", "I will not lie about the ham.", "Isaac went to the bazaar."])
    assert.equal(everydaySpelling(english), english);
  assert.equal(everydaySpelling("Ham IaaS ke lie https://x.com/lie dekhenge."),
    "Hum IaaS ke liye https://x.com/lie dekhenge.");
});

test("silence is cut from the edges only, with a margin", () => {
  const clip = new Float32Array(16000 * 5);
  clip.fill(0.5, 16000 * 2, 16000 * 2.5).fill(0.5, 16000 * 3, 16000 * 3.5);
  assert.equal(trimSilence(clip).length / 16000, 1.5 + 0.6);
  const silent = new Float32Array(16000);
  assert.equal(trimSilence(silent), silent);
});

test("Hindi and Hinglish use a Roman-script model, English does not", () => {
  for (const quality of ["fast", "accurate"]) {
    assert.equal(weightsFor(quality, "hi"), weightsFor(quality, "hinglish"));
    assert.match(weightsFor(quality, "hi").repo, /Hindi2Hinglish/);
    assert.doesNotMatch(weightsFor(quality, "en").repo, /Hinglish/);
  }
});
