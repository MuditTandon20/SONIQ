"""Everyday Hinglish spelling, and conservative opt-in cleanup.

The original transcript is always retained.
"""

import re


MODES = ("verbatim", "clean", "paragraphs")


# The Hinglish models spell by strict transliteration ("chaahie", "vah"). These are the
# everyday chat spellings of common Hindi words, as "model everyday". The browser demo
# has the same list in web/speech.ts; a test keeps the two equal.
_EVERYDAY = dict(pair.split() for pair in """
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
""".split(","))

# The models spell English correctly, so a word that is also English ("lie", "ham") or a
# double "aa" ("bazaar", "Isaac") is respelled only next to one of these Hindi words.
_ALSO_ENGLISH = {"lie", "ham"}
_HINDI = set("""
hai hain hoon tha thi aur nahi nahin kya kyon ka ke ko ki mein bhi toh yah yeh vah woh mera meri mere
mujhe tum aap aapka aapke aapko apna apne apni uska uske iska iske unka unke kar karo karna karke
karte karta karti raha rahe rahi gaya gaye gayi liye abhi bahut kuch kuchh phir lekin agar jaldi
""".split()) | (_EVERYDAY.keys() - _ALSO_ENGLISH)

# Links, addresses and file names stay whole; other words are looked at one by one.
_WORDS = re.compile(r"\S*[/\\@_]\S*|[A-Za-z]+")


def everyday_spelling(text: str) -> str:
    """Respell a Hinglish model's words the way people type them; never add or drop one."""
    hindi = any(word.lower() in _HINDI for word in re.findall("[A-Za-z]+", text))

    def respell(match):
        word = match.group()
        lower = word.lower()
        # "IaaS" and "AAA" are names, not Hindi. This also passes over links.
        if not hindi or word[1:] != lower[1:] or not word.isalpha():
            return word
        spelled = _EVERYDAY.get(lower)
        if spelled is None:
            # "bataana" -> "batana"; the first syllable keeps "aa", as in "jaana" and "baarish".
            vowel = re.search("[aeiou]", lower)
            start = vowel.end() if vowel else len(lower)
            spelled = lower[:start] + lower[start:].replace("aa", "a")
        if spelled == lower:
            return word
        return spelled if word[0] == lower[0] else spelled[0].upper() + spelled[1:]

    return _WORDS.sub(respell, text)


def clean_text(text: str, mode="verbatim", remove_fillers=False) -> str:
    if mode not in MODES:
        raise ValueError("Unknown writing mode.")
    if mode == "verbatim":
        return text
    # Do not alter identifiers, numbers, capitalization, punctuation or spelling.
    # Inline code, URLs, commands and all digit-bearing transcripts stay verbatim.
    if re.search(r"\d|https?://|`|[\\/_=]|--|\$", text):
        return text
    cleaned = re.sub(r"[ \t]+", " ", text).strip()
    if remove_fillers:
        cleaned = re.sub(r"(?i)(?<!\w)(?:um|uh)(?!\w)[, ]*", "", cleaned).strip()
    if mode == "paragraphs":
        cleaned = re.sub(r"(?<=[.!?।]) +(?=\S)", "\n\n", cleaned)
    return cleaned
