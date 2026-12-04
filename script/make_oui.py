#!/usr/bin/env python3
"""Convertit les registres IEEE en table compacte `PREFIXE<TAB>Fabricant`.

Usage : python3 script/make_oui.py oui.csv mam.csv oui36.csv > crates/core/data/oui.tsv
Sources publiques :
  https://standards-oui.ieee.org/oui/oui.csv       (MA-L, 6 chiffres hexa)
  https://standards-oui.ieee.org/oui28/mam.csv     (MA-M, 7 chiffres)
  https://standards-oui.ieee.org/oui36/oui36.csv   (MA-S, 9 chiffres)
"""
import csv
import sys

rows = {}
for path in sys.argv[1:]:
    with open(path, newline="", encoding="utf-8") as f:
        for r in csv.DictReader(f):
            prefix = r["Assignment"].strip().upper()
            name = " ".join(r["Organization Name"].split())
            if len(prefix) in (6, 7, 9) and name:
                rows[prefix] = name
for prefix in sorted(rows):
    print(f"{prefix}\t{rows[prefix]}")
