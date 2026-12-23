// Whisper loses words when a clip opens with silence, so quiet edges are cut.
// A short margin stays, because soft first consonants sit below the threshold.
export function trimSilence(samples: Float32Array, rate = 16000): Float32Array {
  const frame = rate / 50;
  const loudness: number[] = [];
  for (let start = 0; start + frame <= samples.length; start += frame) {
    let energy = 0;
    for (let i = start; i < start + frame; i++) energy += samples[i] ** 2;
    loudness.push(Math.sqrt(energy / frame));
  }
  const threshold = Math.max(...loudness, 0) * 0.05;
  const loud = loudness.map((value) => value > threshold);
  const first = loud.indexOf(true);
  if (first < 0) return samples;
  const margin = rate * 0.3;
  const last = loud.lastIndexOf(true);
  return samples.slice(Math.max(0, first * frame - margin), (last + 1) * frame + margin);
}

// The Hinglish models spell by strict transliteration ("chaahie", "vah").
// These are the everyday chat spellings of very common Hindi words.
const everyday: Record<string, string> = {
  vah: "woh", vahi: "wahi", vahaan: "wahan", yahaan: "yahan", yah: "yeh", kahaan: "kahan",
  jahaan: "jahan", chaahie: "chahiye", chaahe: "chahe", islie: "isliye", lie: "liye",
  kie: "kiye", mainne: "maine", ham: "hum", hamen: "humein", hamein: "humein",
  hamne: "humne", hamaara: "hamara", unhen: "unhe", inhen: "inhe", unhonne: "unhone",
  inhonne: "inhone", tumhen: "tumhe", jismen: "jisme", ismen: "isme", usmen: "usme",
  unmen: "unme", inmen: "inme", kismen: "kisme", donon: "dono", haphte: "hafte",
  haphta: "hafta", saph: "saaf", pichhale: "pichle", pichhla: "pichla", pichhli: "pichli",
  pichhle: "pichle", agale: "agle", agala: "agla", achchha: "accha", achchhi: "acchi",
  achchhe: "acche", kuchh: "kuch", khatm: "khatam", vaala: "wala", vaali: "wali", vaale: "wale",
  thik: "theek", nahin: "nahi", kyon: "kyun", kyonki: "kyunki", gae: "gaye",
  chaahta: "chahta", chaahte: "chahte", chaahti: "chahti",
};

export function everydaySpelling(text: string): string {
  return text.replace(/[A-Za-z]+/g, (word) => {
    const lower = word.toLowerCase();
    // "bataana" -> "batana"; short words such as "kaam" and "aaya" keep "aa".
    const spelled = everyday[lower]
      ?? ((lower.match(/[aeiou]+/g) ?? []).length > 1 ? lower.replace(/(?<=[a-z])aa/g, "a") : lower);
    if (spelled === lower) return word;
    return word[0] === lower[0] ? spelled : spelled[0].toUpperCase() + spelled.slice(1);
  });
}
