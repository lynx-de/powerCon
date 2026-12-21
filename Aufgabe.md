# Aufgabe

## Ziel

Eine Software zur Erfassung von Stromzählerständen.

## Kompatibilität

Mehrsprachig, Linux, MacOs und Windows



## Details

Wir brauchen Stromkreisläufe, die mehrere Stromzähle beinhalten können. Beispielsweise werden die Stromzähler hin und wieder ausgetauscht und bekommen neue IDs.

Stromzähler können HT/NT oder nur normal haben. (1.8.0 1.8.1 1.8.2 etc). Das muss man je Zähler Einstellen können.

Die Speicherung kann lokale (build in sqlite) oder remote über mySQL, mariaDB pder posgresql erfolgen.

neben den einstellungen für den Stromverbrauch je zähler, soll auch der Strompreis für verschiedene Zeiträume definiert werden können.

Die Werte sollen auch als Auswertung dargestellt werden. Sinnvolle diagramme und statistiken.


