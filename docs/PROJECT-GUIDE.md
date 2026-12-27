# SONIQ ko samjho

SONIQ ek Windows dictation app hai. Tum microphone button dabate ho, bolte ho, phir stop karte ho. Speech model isi computer par audio sun kar text banata hai. Pehla model download internet use karta hai. Cached model ke saath recognition offline chalta hai.

## Ek sentence ka safar

Maan lo tum bolte ho “कल meeting है”. Preferences mein Hinglish choose karo, phir Save karo.

1. **Start.** React ka button Rust ko recording shuru karne ka message bhejta hai. Global shortcut se bhi yahi flow shuru hota hai. Shortcut wale flow mein, agar insertion on hai, Rust pehle focused field ki identity leta hai.
2. **Capture.** Rust Windows input device kholta hai. Stereo input ke channels ko mila kar mono samples banata hai. Screen ke neeche chhoti bar awaaz ka level dikhati hai. Preferred headset missing ho to app Windows ka current default use karta hai. Agli recording mein headset dobara check hota hai.
3. **Stop.** Button ya shortcut release par Rust capture band karta hai aur is session ke temporary folder mein WAV banata hai. Recording ki limit 120 seconds hai. WAV mein sound ke samples aur unka sample rate hota hai.
4. **Recognize.** Rust worker ko ek JSON line bhejta hai. Python WAV ko mono 16 kHz mein decode karta hai. Iska matlab har second 16,000 audio samples. Whisper ke multilingual weights se faster-whisper words predict karta hai. Model ko har sentence par dobara load karne ki zarurat nahi hoti.
5. **Review.** Worker original text aur selected cleanup mode ka text bhejta hai. Rust session number check karta hai aur React result dikhata hai. Insertion original field ko dobara verify karta hai, clipboard thodi der udhaar leta hai, paste karta hai aur purana clipboard wapas rakhta hai.
6. **Finish.** App temporary session directory release karta hai. Agli recording purana preview replace karti hai. CLI ka `record` command alag hai: uska purpose tumhare diye path par WAV rakhna hai.

## Source kahan padhein

| Sawaal | File | Kya dekhna hai |
| --- | --- | --- |
| Buttons aur settings kaise kaam karte hain? | [App.tsx](../src/App.tsx) | `useEngine` pehle state events sunta hai, phir startup snapshot leta hai. Preferences edit aur save alag actions hain. |
| Kaun decide karta hai ki recording allowed hai? | [main.rs](../src-tauri/src/main.rs) | Runtime ready, recording, transcribing aur error states rakhta hai. Session ID stale results ko rokta hai. |
| Mic se actual samples kahan aate hain? | [capture.rs](../src-tauri/src/capture.rs) | Device selection, sample conversion aur bounded memory buffer. |
| Python process ko kaun chalata hai? | [worker.rs](../src-tauri/src/worker.rs), [worker.py](../soniq/worker.py) | Rust process supervise karta hai. Python line-by-line commands process karta hai. Worker generation se old process ka late message ignore hota hai. |
| Speech model ko kya diya jata hai? | [asr.py](../soniq/asr.py), [audio.py](../soniq/audio.py) | Model load, script hint, local decoding, silence filter aur segment iteration. |
| Text badal sakta hai? | [text.py](../soniq/text.py) | Verbatim default hai. Optional cleanup whitespace ya fillers badal sakta hai. Original view se comparison karo. |
| Windows mein typing safe kaise rakhi? | [native.rs](../src-tauri/src/native.rs) | Password status, field identity, process, modifiers aur cancellation check. |
| Settings kaise bachti hain? | [settings.rs](../src-tauri/src/settings.rs) | Validation ke baad same directory mein temp file likh kar replace hoti hai. |
| Accuracy kaise measure hoti hai? | [evaluation.py](../soniq/evaluation.py), [experiments.py](../soniq/experiments.py) | Independent reference se comparison, corpus scores aur timing. Experiments fixed chunks ka effect dikhate hain. |
| Installer mein Python kahan se aata hai? | [packaging script](../scripts/package-worker.ps1) | PyInstaller worker aur native libraries ko bundle karta hai. Tauri unhe installer ke resources mein rakhta hai. |

## Interview practice

**1. Is project mein tumhara engineering contribution kya hai?**  
Speech recognition ke liye existing multilingual Whisper use hua. Project ka kaam microphone control, local inference, Windows text insertion, privacy, packaging aur measurement ko ek usable app mein jodna hai. Interview mein ek decision choose karke uska code aur test dikhao.

**2. React, Rust aur Python teenon kyun?**  
React controls aur transcript render karta hai. Rust ko Windows shortcut, microphone aur focused field ka access hai. Python mein existing speech engine aur evaluation code reuse hota hai. Is choice ki cost teen build toolchains aur process ke beech message handling hai.

**3. Ek hi Python worker kyun rakhte ho?**  
Weights load karna startup cost hai. Worker model ko memory mein rakhta hai aur multiple recordings serve karta hai. Isse repeat loading bachti hai, lekin app open rehne tak model RAM use karta hai. Worker fail ho to desktop reload offer karta hai.

**4. Hindi, English aur Hinglish mein difference kaise handle kiya?**  
English mode English language select karta hai. Default mode English, Hindi aur Hinglish teeno samajhta hai aur English letters mein likhta hai ([D22](DECISIONS.md)). Model ka output script aur English spelling reference se compare karte hain. Auto-detect short clips mein dominant language chun sakta hai. Latest tested settings aur scores [benchmark notes](BENCHMARKS.md) mein hain.

**5. WER ko example se samjhao.**  
Reference “send the blue file” hai. Output “send blue file” mein “the” missing hai. Ek deletion aur chaar reference words se WER 25% hai. Puri corpus mein substitutions, deletions aur insertions ka total sab reference words se divide hota hai. Extra words bahut aa jayein to WER 100% se upar bhi ja sakta hai.

**6. Hinglish mein WER akela kyun insufficient hai?**  
“meeting” aur “मीटिंग” ek hi spoken word ho sakte hain. Literal WER script difference ko error count karta hai. CER batata hai characters kitne badle. Names, amounts aur negation ke liye actual examples ka human review bhi chahiye.

**7. Latency kaun si report karoge?**  
Model startup alag hai, file decoding alag aur inference alag. Agar 10 seconds audio ko recognize karne mein 2 seconds lagein, inference real-time factor 0.2 hai. User ko feel hone wala delay shortcut release se usable text tak hota hai. Uske liye end-to-end timing chahiye.

**8. Preview aur final transcript alag kyun ho sakte hain?**  
Preview lagbhag har chaar seconds par latest 12 seconds decode karta hai. Ek waqt par ek preview request hoti hai. Final pass poori recording dekhta hai, isliye pehle ke words bhi badal sakte hain. Insertion sirf final text par hota hai.

**9. Cancel ke turant baad purana result aaye to?**  
Cancel session number badalta hai. Rust reply ka number current session se compare karta hai. Inference chal rahi ho to worker restart ho sakta hai. Already delivered characters target app mein reh sakte hain, isliye app user ko field review karne ko kehta hai.

**10. Windows integration ka ek real bug batao.**  
Notepad mein Windows ne input events accept kiye, lekin fixture mein actual characters galat the. Team ne target field ka final text compare karke issue pakda. Verified Notepad editor ke liye synchronous character delivery use hui. Browser input ka apna test hai. Exact observations [challenge log](CHALLENGES.md) mein hain.

**11. Security ke kaun se trade-offs hain?**  
Model weights ka download explicit hai. Transcript ko code ki tarah run karne ka koi feature nahi hai. Auto insertion default on hai, aur Preferences se band ho sakta hai. Windows focus check aur actual input ko ek atomic operation mein combine nahi karta. Sensitive text ke liye preview aur manual copy available hain. Copy ke baad clipboard Windows manage karta hai.

**12. Kaise decide karoge ki next model ship karna hai?**  
Same licensed recordings, references, normalization aur decoding settings par compare karo. Har language ka WER, latency aur resource cost dekho. Settings choose karne ke baad naye speakers ke untouched examples par confirm karo. Model ya prompt ko numbers dekh kar select kiya ho to usi set ko final independent proof mat bolo.
