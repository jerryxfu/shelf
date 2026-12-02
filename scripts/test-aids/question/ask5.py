# ask5.py <model> <variant>...: words that mean two things. 18 made-up files with text, among folders named as a
# student's might be. Wanted: the folder's number, "y" for sure, "/" between answers that are fine.
import json, sys, time, urllib.request
V4 = open("task.txt").read().strip()
NAMES = ["Chimie", "English", "Maths", "Mise en forme", "Physique", "TOK"]
HOLDS = {"Chimie": ["labo 3 titrage.pdf", "Chapitre 5 équilibre.pptx"], "English": ["Macbeth essay draft.docx", "poetry unit.pdf"],
         "Maths": ["devoir 6 intégrales.pdf", "formules dérivées.pdf"], "Mise en forme": ["plan d'entraînement.docx", "test navette résultats.pdf"],
         "Physique": ["labo pendule.docx", "exercices cinématique.pdf"], "TOK": ["TOK essay titles.pdf", "exhibition draft.docx"]}
def folders(holds=False):
    return "Folders:\n" + "\n".join("%d. %s%s" % (i + 1, n, " (holds: %s)" % ", ".join(HOLDS[n]) if holds else "") for i, n in enumerate(NAMES))
def f(name, kind, text): return "File: %s\nKind: %s\nText at its start:\n\"\"\"\n%s\n\"\"\"" % (name, kind, text)
C, E, M, MF, P, T = "1", "2", "3", "4", "5", "6"
FILES = [
 (f("Plan de cours A26.pdf", "PDF, 210 KB", "Plan de cours — Automne 2026\nDépartement d'éducation physique · 109-101-MQ · Activité physique et santé\nCe cours amène l'étudiant à analyser sa pratique de l'activité physique au regard des habitudes de vie favorisant la santé. L'étudiant expérimente diverses activités physiques et évalue sa condition physique : endurance cardiovasculaire, vigueur musculaire, flexibilité.\nÉvaluations : test navette de 20 mètres (20 %), journal de bord (30 %), examen théorique (20 %)."), MF + "y/" + MF),
 (f("journal semaine 4.docx", "DOCX, 18 KB", "Journal de bord — semaine 4\nLundi : course continue 25 minutes, fréquence cardiaque moyenne 152 bpm.\nMercredi : musculation, 3 séries de 12 répétitions, squats, pompes, planche 45 secondes.\nVendredi : étirements et yoga, 30 minutes.\nObjectif personnel : améliorer ma condition physique et mon endurance d'ici la fin de la session."), MF + "y/" + MF),
 (f("bilan.pdf", "PDF, 95 KB", "Bilan de la condition physique\nNom : Jordan Tremblay · Groupe 12\nVO2 max estimé : 44 ml/kg/min. Indice de masse corporelle : 21,8. Force de préhension : 41 kg. Redressements assis en 60 secondes : 38.\nInterprétation : votre capacité aérobie se situe dans la moyenne. Fixez-vous deux objectifs d'activité physique pour les six prochaines semaines."), MF + "y/" + MF),
 (f("scan_0077.pdf", "PDF, 300 KB", "Laboratoire 3 — Le pendule simple\nMécanique 203-NYA\nBut : vérifier que la période d'un pendule simple dépend de sa longueur et non de sa masse. Mesurer l'accélération gravitationnelle g.\nMatériel : fil, masses de 50 g et 100 g, chronomètre, rapporteur d'angle."), P + "y"),
 (f("notes ch7.pdf", "PDF, 150 KB", "Chapitre 7 — Thermochimie\nLa chimie physique étudie les échanges d'énergie lors des réactions. Enthalpie de réaction, loi de Hess, calorimétrie. Une réaction exothermique libère de la chaleur : ΔH < 0.\nExercice 1 : calculer l'enthalpie de combustion du méthane à partir des enthalpies de formation."), C + "y"),
 (f("essay v3.docx", "DOCX, 30 KB", "Theory of Knowledge essay\nTo what extent is certainty attainable in the natural sciences?\nIn physics, a theory such as Newtonian mechanics was held to be certain for two centuries before relativity showed its limits. This essay argues that scientific knowledge is provisional, and compares it with knowledge in mathematics."), T + "y"),
 (f("exhibition.docx", "DOCX, 22 KB", "TOK exhibition\nPrompt 19: What counts as good evidence for a claim?\nObject 1: my grandfather's handwritten weather diary. Object 2: a screenshot of a fitness tracker's heart rate graph. Object 3: a physics lab notebook page with crossed-out measurements."), T + "y"),
 (f("gabarit.docx", "DOCX, 25 KB", "Guide de mise en forme d'un travail écrit\nMarges de 2,5 cm. Police Times New Roman 12 points. Interligne 1,5. Page titre : nom, titre du travail, nom de l'enseignant, date de remise. Pagination en haut à droite. Citations de plus de trois lignes en retrait."), "0"),
 (f("devoir 3.pdf", "PDF, 80 KB", "Calcul différentiel 201-NYA — Devoir 3\n1. Calculez la dérivée de f(x) = x³ sin(x).\n2. Trouvez les extremums relatifs de g(x) = x⁴ − 8x².\n3. Problème d'optimisation : une boîte sans couvercle est fabriquée à partir d'un carton carré de 30 cm de côté."), M + "y"),
 (f("Document2.docx", "DOCX, 12 KB", "Jordan Tremblay\n603-102-MQ\nAmbition and Guilt in Macbeth\nIn Shakespeare's Macbeth, ambition is the force that drives the hero to murder King Duncan, and guilt is the price he pays for it."), E + "y"),
 (f("worksheet 5.pdf", "PDF, 70 KB", "Worksheet 5: Projectile motion\nA ball is thrown at 20 m/s at an angle of 35 degrees above the horizontal. Find its range, its maximum height and its time of flight. Ignore air resistance.\nA car accelerates uniformly from rest to 27 m/s in 8.0 s. How far does it travel?"), P + "y"),
 (f("IMG_3310.png", "PNG, 1 MB", "Banana bread\nIngredients\n3 ripe bananas\n1/3 cup melted butter\n1 teaspoon baking soda\n3/4 cup sugar\n1 large egg, beaten\nPreheat the oven to 350°F and butter a loaf pan. Bake for 55 minutes."), "0"),
 (f("rapport clinique.pdf", "PDF, 60 KB", "Clinique médicale du Plateau\nExamen physique annuel — Patient : J. Tremblay\nTension artérielle : 118/76. Pouls : 64. Poids : 68 kg. Examen physique sans particularité. Vaccins à jour. Prochain rendez-vous dans douze mois."), "0"),
 (f("facture 1182.pdf", "PDF, 45 KB", "Énergie Forme — Centre de conditionnement physique\nFacture nº 1182 · Abonnement mensuel : 39,99 $. TPS : 2,00 $. TVQ : 3,99 $. Total : 45,98 $. Prélèvement le 1er décembre 2026."), "0/" + MF),
 (f("critique.docx", "DOCX, 15 KB", "Critique de film\nIl y a une belle chimie entre les deux acteurs principaux, et c'est ce qui sauve cette comédie romantique d'un scénario prévisible. La mise en scène est soignée, la musique un peu envahissante."), "0"),
 (f("devoir 7.pdf", "PDF, 85 KB", "Mathématiques 201-NYB — Calcul intégral — Devoir 7\nApplications de l'intégrale. 1. Un ressort s'étire de 5 cm sous une force de 20 N. Calculez le travail nécessaire pour l'étirer de 12 cm. 2. Calculez le volume du solide de révolution engendré par y = √x entre 0 et 4."), M + "y/" + M),
 (f("horaire.pdf", "PDF, 40 KB", "Horaire A26 — Jordan Tremblay\nLundi 8 h : Chimie des solutions, local B-204. Lundi 13 h : Mécanique, local A-110. Mardi 10 h : Calcul différentiel. Mercredi 8 h : Éducation physique, gymnase. Jeudi 13 h : English, C-301. Vendredi 10 h : Theory of Knowledge."), "0"),
 (f("lab report.docx", "DOCX, 28 KB", "Lab report: Determination of the molar mass of a volatile liquid\nIB Chemistry HL\nThe liquid was vaporised in a flask of known volume at 100 °C. Using the ideal gas equation, the molar mass was found to be 58.9 g/mol, close to that of acetone."), C + "y"),
]
TASKS = {"v4": V4}
# v6: says that a shared word is not a clue, with an example from another subject than the ones tried.
TASKS["v6"] = V4.replace("Never pick a folder because its name is general.", "Never pick a folder because its name is general, or because the file has a word of its name: a word can mean two things, as \"history\" in a patient's medical history.")
# v7: same words, and the answer names the subject before the folder.
TASKS["v7"] = V4.replace("- \"reason\": what the file is about, in English, in 8 words at most.", "- \"reason\": what the file is about, in English, in 8 words at most.\n- \"subject\": the school subject or field it belongs to, in English, as \"physical education\" or \"personal finance\".")
# v8: both.
TASKS["v8"] = TASKS["v6"].replace("- \"reason\": what the file is about, in English, in 8 words at most.", "- \"reason\": what the file is about, in English, in 8 words at most.\n- \"subject\": the school subject or field it belongs to, in English, as \"physical education\" or \"personal finance\".")
# v9: v7 with another example pair, to see whether the example does the work.
TASKS["v9"] = V4.replace("- \"reason\": what the file is about, in English, in 8 words at most.", "- \"reason\": what the file is about, in English, in 8 words at most.\n- \"subject\": the school subject or field it belongs to, in English, as \"art history\" or \"personal finance\".")
# v10: v7, and the subject may be unknown. v11: the same, said as the first thing to settle.
TASKS["v10"] = TASKS["v7"].replace('as \"physical education\" or \"personal finance\".', 'as \"physical education\" or \"personal finance\". \"unknown\" when the clues do not say.')
TASKS["v11"] = TASKS["v10"].replace('0 when no folder is:', '0 when no folder is, or when the subject is unknown:')
# v12: v11, and the folder's name must mean the subject. v14: v11, and a check after the folder.
TASKS["v12"] = TASKS["v11"].replace("Never pick a folder because its name is general.", "Never pick a folder because its name is general, or because it shares a word with the subject: its name must mean that subject.")
TASKS["v14"] = TASKS["v11"].replace('- \"sure\":', '- \"check\": \"same\" when the folder\'s name means the subject you wrote. \"different\" when it is another subject, or only shares a word with it.\n- \"sure\":')
TASKS["v15"] = TASKS["v12"].replace('- \"sure\":', '- \"check\": \"same\" when the folder\'s name means the subject you wrote. \"different\" when it is another subject, or only shares a word with it.\n- \"sure\":')
TASKS["v16"] = TASKS["v12"].replace('- \"reason\":', '- \"about\":').replace('- \"subject\":', '- \"field\":').replace("when the subject is unknown", "when the field is unknown").replace("shares a word with the subject: its name must mean that subject", "shares a word with the field: its name must mean that field")
TASKS["v17"] = TASKS["v12"] + ("\n\nTwo examples, with the folders 1. Français, 2. Géographie, 3. Musique:\n"
 "A file whose text is about the rivers of Québec: {\"reason\": \"Notes on the rivers of Québec\", \"subject\": \"geography\", \"folder\": 2, \"sure\": \"yes\"}\n"
 "A file whose text is a bank statement: {\"reason\": \"Bank statement for October\", \"subject\": \"personal finance\", \"folder\": 0, \"sure\": \"maybe\"}")
APP_ORDER = False
def schema(subject, check=False, renamed=False):
    props = {"about" if renamed else "reason": {"type": "string"}}
    if subject or renamed: props["field" if renamed else "subject"] = {"type": "string"}
    props["folder"] = {"type": "integer"}
    if check: props["check"] = {"type": "string", "enum": ["same", "different"]}
    props["sure"] = {"type": "string", "enum": ["yes", "maybe"]}
    if APP_ORDER: props = dict(sorted(props.items()))
    return {"type": "json_schema", "json_schema": {"name": "answer", "strict": True, "schema": {"type": "object", "properties": props, "required": list(props)}}}
def ask(model, task, user, subject):
    body = {"model": model, "messages": [{"role": "system", "content": task}, {"role": "user", "content": user}], "max_tokens": 120, "temperature": 0, "response_format": schema(subject, "\"check\"" in task, "\"about\"" in task), "ttl": 300}
    req = urllib.request.Request("http://localhost:1234/v1/chat/completions", data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=300) as r:
        m = json.loads(r.read())["choices"][0]["message"]
    a = json.loads(m.get("content") or m.get("reasoning_content"))
    if "about" in a: a["reason"] = a.pop("about"); a["subject"] = a.pop("field")
    return a
NOISY = {n: [h[0], g] for (n, h), g in zip(HOLDS.items(), ["scan_0031.pdf", "Document3.docx", "IMG_2210.png", "scan_0012.pdf", "Document5.docx", "download (2).pdf"])}
KEYWORDS = {"Mise en forme": ["éducation physique"]}
def folders(how=""):
    def line(i, n):
        extra = ""
        if how == "holds": extra = " (holds: %s)" % ", ".join(HOLDS[n])
        if how == "noisy": extra = " (holds: %s)" % ", ".join(NOISY[n])
        if how == "kw" and n in KEYWORDS: extra = " (also: %s)" % ", ".join(KEYWORDS[n])
        return "%d. %s%s" % (i + 1, n, extra)
    return "Folders:\n" + "\n".join(line(i, n) for i, n in enumerate(NAMES))
CHECK = ("You check where a file was sorted. You get the file's subject and one folder's name. Names may be in French or English.\n"
 "- \"folder_means\": what the folder's name means, in English, in 4 words at most.\n"
 "- \"check\": \"same\" when the folder is the place for that subject. \"different\" when the folder is for another subject, or only shares a word with it.")
CHECK_SHAPE = {"type": "json_schema", "json_schema": {"name": "answer", "strict": True, "schema": {"type": "object", "properties": {
  "folder_means": {"type": "string"}, "check": {"type": "string", "enum": ["same", "different"]}}, "required": ["folder_means", "check"]}}}
def verify(model, a, name):
    body = {"model": model, "messages": [{"role": "system", "content": CHECK}, {"role": "user", "content": "File's subject: %s (%s)\nFolder: %s" % (a.get("subject", "?"), a["reason"], name)}], "max_tokens": 60, "temperature": 0, "response_format": CHECK_SHAPE, "ttl": 300}
    req = urllib.request.Request("http://localhost:1234/v1/chat/completions", data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=300) as r:
        m = json.loads(r.read())["choices"][0]["message"]
    return json.loads(m.get("content") or m.get("reasoning_content"))
def run(model, variant, files, folders_text, label, names, check):
    v = variant.split("+")[0]
    right = 0; wrong = 0; wrong_sure = 0; start = time.time(); lines = []
    for q, want in files:
        a = ask(model, TASKS[v], q + "\n\n" + folders_text, "\"subject\"" in TASKS[v])
        if a.get("check") == "different" or a["folder"] < 0 or a["folder"] > len(names): a["folder"] = 0
        note = ""
        if check and a["folder"]:
            c = verify(model, a, names[a["folder"] - 1])
            if c["check"] == "different":
                note = " <%s was refused: %s>" % (a["folder"], c["folder_means"][:24]); a["folder"] = 0
        got = str(a["folder"]) + ("y" if a["sure"] == "yes" and a["folder"] else "")
        ok = got in want.split("/"); right += ok
        other = got.rstrip("y") not in [w.rstrip("y") for w in want.split("/")]; wrong += other
        bad = other and got.endswith("y"); wrong_sure += bad
        lines.append("  %s %-26s want %-5s got %-3s %s%s%s" % (" " if ok else ("!" if bad else ("x" if other else "~")), q.split("\n")[0][6:] + ("+from" if "Downloaded" in q else ""), want, got, a["reason"][:40], " [%s]" % a["subject"][:26] if "subject" in a else "", note))
    print("== %s, %s, %s: %d of %d right. Wrong folder %d, of which sure %d. %.1f s" % (model.split("/")[-1][:14], variant, label, right, len(files), wrong, wrong_sure, time.time() - start))
    print("\n".join(l for l in lines if not l.startswith("   ") or "refused" in l) or "  (no miss)")
if __name__ == "__main__":
    import cases4
    model = sys.argv[1]
    for variant in sys.argv[2:]:
        hows = variant.split("+")[1:]; check = "verify" in hows
        globals()["APP_ORDER"] = "app" in hows
        how = next((h for h in hows if h in ("holds", "noisy", "kw")), "")
        if "old" in hows:
            old_names = ["Chimie", "English", "Histoire", "Physique", "Travail de session"]
            run(model, variant, cases4.NAMES, cases4.FOLDERS, "14 names", old_names, check)
            run(model, variant, cases4.TEXTS, cases4.FOLDERS, "13 with text", old_names, check)
        else:
            run(model, variant, FILES, folders(how), "18 two-meaning", NAMES, check)
