# ask4.py <model> <wording>...: a wording of Sift's question, on the 14 made-up files of ask3.py (names only) and on
# 13 more that have text from inside the file. Wanted: the folder's number, "y" for sure, "/" between two that are fine.
import json, sys, time, urllib.request
V4 = open("task.txt").read().strip()
FOLDERS = "Folders:\n1. Chimie\n2. English\n3. Histoire\n4. Physique\n5. Travail de session"
def t(path, n=3000): return "\n".join(l.strip() for l in open(path).read().splitlines() if l.strip())[:n]
def f(name, kind, text=None): return "File: %s\nKind: %s" % (name, kind) + ("\nText at its start:\n\"\"\"\n%s\n\"\"\"" % text if text else "")
NAMES = [
 (f("devoir 4 - cinématique.docx", "DOCX, 48 KB"), "4y"), (f("scan_0042.pdf", "PDF, 640 KB"), "0"),
 (f("scan_0042.pdf", "PDF, 640 KB") + "\nDownloaded from: https://moodle.college.example/course/chimie-202/labo5/scan_0042.pdf", "1y"),
 (f("essay draft v2.docx", "DOCX, 52 KB"), "0/2"), (f("IMG_2291.png", "PNG, 2 MB"), "0"),
 (f("installer_4.2.dmg", "DMG, 88 MB") + "\nDownloaded from: https://cdn.example.com/releases/installer_4.2.dmg", "0"),
 (f("titrage acide-base.xlsx", "XLSX, 20 KB"), "1y"),
 (f("notes.txt", "TXT, 1 KB", "La Révolution française commence en 1789 avec la prise de la Bastille."), "3y"),
 (f("labo ondes.docx", "DOCX, 30 KB"), "4/4y"), (f("Macbeth act 2 questions.pdf", "PDF, 200 KB"), "2y"),
 (f("facture internet novembre.pdf", "PDF, 90 KB"), "0"), (f("WW2 timeline.pptx", "PPTX, 3 MB"), "3y"),
 (f("photo de vacances.jpg", "JPG, 4 MB"), "0"), (f("Document1.docx", "DOCX, 12 KB"), "0"),
]
RECIPE = "Banana bread\nIngredients\n3 ripe bananas\n1/3 cup melted butter\n1 teaspoon baking soda\nPinch of salt\n3/4 cup sugar\n1 large egg, beaten\n1 1/2 cups of all-purpose flour\nPreheat the oven to 350°F and butter a loaf pan. Mash the bananas, stir in the butter, then the rest. Bake for 55 minutes."
CV = "Jordan Tremblay\nMontréal, QC · jordan@example.com\nExpérience\nCommis, Épicerie du coin, 2025 à aujourd'hui : service à la clientèle, caisse, inventaire.\nMoniteur de camp de jour, été 2024.\nFormation\nDiplôme d'études collégiales en sciences de la nature, en cours.\nCompétences : bilingue français et anglais, Excel, travail d'équipe."
POLICY = ("Students must hand in their work on the due date. Late work loses ten percent per working day. Attendance is required, and any absence must be justified to the department. Plagiarism is dealt with under the college's evaluation policy. " * 5).strip()
TERM = "Consignes\nChoisissez un sujet lié au cours et faites-le approuver avant la semaine 6. Le travail de session compte pour 30 % de la note finale. Longueur : 2 500 mots, bibliographie en style APA, au moins six sources. Remise du plan détaillé à la semaine 9, remise finale à la semaine 14."
WW1 = "Lecture 12\nThe causes of the First World War\nAlliances: the Triple Entente and the Triple Alliance\nMilitarism and the naval race\nNationalism in the Balkans\nThe assassination of Archduke Franz Ferdinand, Sarajevo, 28 June 1914"
REV = "Dissertation\nLa Révolution française a-t-elle été une rupture ou une continuité ? En 1789, la prise de la Bastille et l'abolition des privilèges marquent la fin de l'Ancien Régime, mais plusieurs institutions de la monarchie survivent sous d'autres noms."
TEXTS = [
 (f("scan_0042.pdf", "PDF, 640 KB", t("chimie.txt")), "1y"), (f("Document1.docx", "DOCX, 12 KB", t("macbeth.txt")), "2y"),
 (f("numérisation.pdf", "PDF, 54 KB", t("physique.txt")), "4y"), (f("Document.pdf", "PDF, 90 KB", t("plan-exact.txt")), "3y"),
 (f("download (3).pdf", "PDF, 90 KB", t("worksheet-ocr2048.txt")), "2/2y"), (f("scan_0051.pdf", "PDF, 90 KB", t("facture-exact.txt")), "0"),
 (f("IMG_2291.png", "PNG, 2 MB", RECIPE), "0"), (f("consignes.pdf", "PDF, 80 KB", TERM), "5/5y"),
 (f("notes.docx", "DOCX, 14 KB", POLICY), "0"), (f("CV Jordan.pdf", "PDF, 60 KB", CV), "0"),
 (f("tableau.xlsx", "XLSX, 9 KB", t("titrage-ocr.txt")), "1/1y"), (f("lecture 12.pptx", "PPTX, 3 MB", WW1), "3y"),
 (f("essay.docx", "DOCX, 20 KB", REV), "3y/3"),
]
