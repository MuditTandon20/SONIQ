"""Print a Markdown table from `soniq evaluate --summary-only --report` files.

Usage: python scripts/summarize-benchmarks.py reports/bench-20261202/*.json
Reads only aggregate fields; summary-only reports contain no transcripts.
"""

import json
from pathlib import Path
import sys


def rows(paths):
    for path in sorted(paths):
        report = json.loads(Path(path).read_text(encoding="utf-8"))
        memory = report.get("peak_process_memory_bytes")
        for config in report["configurations"]:
            yield {
                "language": config["language"], "model": config["model"],
                "beam": config["beam_size"], "clips": config["clips"],
                "audio": config["audio_seconds"], "wer": config["wer"], "cer": config["cer"],
                "rtf": config["real_time_factor"], "median": config["median_inference_seconds"],
                "p95": config["p95_inference_seconds"], "load": config["model_load_seconds"],
                "memory": memory,
            }


def main(paths):
    print("| Language | Model | Beam | Clips | Audio (s) | WER | CER | RTF | Median clip (s) "
          "| p95 clip (s) | Load (s) | Peak RAM (MiB) |")
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    order = {"en": 0, "hi": 1, "hinglish": 2}
    sizes = {"tiny": 0, "base": 1, "small": 2}
    for row in sorted(rows(paths), key=lambda r: (order.get(r["language"], 9),
                                                  sizes.get(r["model"], 9), -r["beam"])):
        p95 = "n/a" if row["p95"] is None else f"{row['p95']:.2f}"
        memory = "n/a" if row["memory"] is None else f"{row['memory'] / 2**20:.0f}"
        print(f"| {row['language']} | {row['model']} | {row['beam']} | {row['clips']} "
              f"| {row['audio']:.1f} | {row['wer']:.2%} | {row['cer']:.2%} | {row['rtf']:.3f} "
              f"| {row['median']:.2f} | {p95} | {row['load']:.2f} | {memory} |")


if __name__ == "__main__":
    main(sys.argv[1:])
