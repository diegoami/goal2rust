# Void receipts of T44 (kept for the record)

These three receipts were made with a defect of the harness, found on 2026-12-19 during T45: `cases.CORPUS_DIR` was hard-coded to `out/T43`, so corpus mode never found T44's corpora
(`out/T44/corpus-*-v4.json`) and **silently fell back to the default generator**. They measured the hand steering, not the search; that is why they equal the hand steering's numbers exactly.
The corpora themselves are valid (the search wrote them correctly). The corrected receipts, made after the lookup was fixed and with strict mode on (a routine without a corpus is an error),
replace them one level up under the same names. Do not cite these.
