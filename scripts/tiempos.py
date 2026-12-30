"""Mediana y percentil 95 de los tiempos que registra vttvBox (HU-180).

  vttvbox.exe > registro.txt          (abrir fichas y reproducir las veces que haga falta)
  python scripts/tiempos.py registro.txt [otro.txt ...]

Lee las líneas de `vttvbox::timing` y saca, en milisegundos:
  - de clic a primer fotograma: `ms_desde_clic` del paso `primer_fotograma`;
  - de ficha a propuesta: `ms_desde_ficha` del paso `propuesta`.
El percentil 95 es el del rango más cercano: con pocas muestras coincide con la mayor.
"""

import math
import re
import statistics
import sys
from pathlib import Path

ANSI = re.compile(r"\x1b\[[0-9;]*m")
LINE = re.compile(r'vttvbox::timing: paso="?(\w+)"? ms_desde_ficha=(\d+) ms_desde_clic=(\d+|-)')
MEASURES = (
    ("clic a primer fotograma", "primer_fotograma", 2),
    ("ficha a propuesta", "propuesta", 1),
)


def samples(text, step, column):
    """Las cifras de `step`: columna 1, desde la ficha; 2, desde el clic."""
    found = LINE.findall(ANSI.sub("", text))
    return [int(of[column]) for of in found if of[0] == step and of[column] != "-"]


def summary(values):
    ordered = sorted(values)
    return statistics.median(ordered), ordered[math.ceil(0.95 * len(ordered)) - 1]


def main(paths):
    if not paths:
        sys.exit(__doc__)
    text = "\n".join(Path(path).read_text("utf-8", "replace") for path in paths)
    for name, step, column in MEASURES:
        values = samples(text, step, column)
        if values:
            median, p95 = summary(values)
            print(f"{name}: mediana {median:.0f} ms, p95 {p95} ms ({len(values)} muestras)")
        else:
            print(f"{name}: sin muestras")


if __name__ == "__main__":
    main(sys.argv[1:])
