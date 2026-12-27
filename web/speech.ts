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
// These are the everyday chat spellings of common Hindi words, as "model everyday".
const everyday = Object.fromEntries(`
vah woh, vahi wahi, vahaan wahan, yahaan yahan, yah yeh, kahaan kahan, jahaan jahan, kyon kyun,
kyonki kyunki, nahin nahi, haalaanki halanki, lie liye, islie isliye, kie kiye, chaahie chahiye,
chaahe chahe, chaahta chahta, chaahte chahte, chaahti chahti, bhaarat bharat,
mainne maine, ham hum, hamen humein, hamne humne, hamaara hamara, hamaare hamare, hamaari hamari,
unhen unhe, inhen inhe, unhonne unhone, inhonne inhone, tumhen tumhe, tumhaara tumhara,
tumhaare tumhare, tumhaari tumhari, jismen jisme, ismen isme, usmen usme, unmen unme, inmen inme,
kismen kisme, mujhase mujhse, tujhase tujhse, usase usse, isase isse, donon dono, kuchh kuch,
achchha accha, achchhi acchi, achchhe acche, bachcha baccha, bachche bacche, bachchon bacchon,
thik theek, zyaada zyada, khatm khatam, saaph saaf, saph saaf, taraph taraf,
kaaphi kaafi, haphta hafta, haphte hafte, saphalta safalta, saphal safal, saphed safed, sirph sirf,
vaapas wapas, vaala wala, vaali wali, vaale wale, vaalon walon, valon walon, vaqt waqt, pahle pehle,
pahla pehla, pahli pehli, pichhla pichla, pichhli pichli, pichhle pichle, pichhale pichle,
agala agla, agale agle, agali agli, puchha poocha, puchho poocho, chaay chai, gaanv gaon,
baahar bahar, raasta rasta, raaste raste, khaana khana, baazaar bazaar, kitaab kitab,
kitaaben kitabein, sidha seedha, sidhe seedhe, jaenge jayenge, jaega jayega,
jaegi jayegi, aaenge aayenge, aaega aayega, aaegi aayegi, gae gaye, padhate padhte, padhati padhti,
rakhate rakhte, rakhati rakhti, chalate chalte, bolate bolte, samajhate samajhte
`.trim().split(/,\s+/).map((pair) => pair.split(" ")));

// The models spell English correctly, so a word that is also English ("lie", "ham") or a
// double "aa" ("bazaar", "Isaac") is respelled only next to one of these Hindi words.
const hindi = new Set([...`
hai hain hoon tha thi aur nahi nahin kya kyon ka ke ko ki mein bhi toh yah yeh vah woh mera meri mere
mujhe tum aap aapka aapke aapko apna apne apni uska uske iska iske unka unke kar karo karna karke
karte karta karti raha rahe rahi gaya gaye gayi liye abhi bahut kuch kuchh phir lekin agar jaldi
`.trim().split(/\s+/), ...Object.keys(everyday).filter((word) => !["lie", "ham"].includes(word))]);

export function everydaySpelling(text: string): string {
  if (!text.match(/[A-Za-z]+/g)?.some((word) => hindi.has(word.toLowerCase()))) return text;
  // Links, addresses and file names stay whole; other words are looked at one by one.
  return text.replace(/\S*[/\\@_]\S*|[A-Za-z]+/g, (word) => {
    const lower = word.toLowerCase();
    // "IaaS" and "AAA" are names, not Hindi. This also passes over links.
    if (word.slice(1) !== lower.slice(1) || /[^A-Za-z]/.test(word)) return word;
    // "bataana" -> "batana"; the first syllable keeps "aa", as in "jaana" and "baarish".
    const spelled = everyday[lower] ?? lower.replace(/(?<=[aeiou][a-z]*)aa/g, "a");
    if (spelled === lower) return word;
    return word[0] === lower[0] ? spelled : spelled[0].toUpperCase() + spelled.slice(1);
  });
}
