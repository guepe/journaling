#!/usr/bin/env python3
"""Génère un coffre FICTIF (notes + photos) dans fixtures/coffre. Aucune donnée personnelle.
Usage : scripts/make_fixtures.py [--many N]   (N journées au lieu de ~45, pour tester la fluidité)"""
import os, random, struct, sys, zlib, datetime, shutil

ROOT = os.path.join(os.path.dirname(__file__), '..', 'fixtures', 'coffre')
many = int(sys.argv[sys.argv.index('--many') + 1]) if '--many' in sys.argv else 0
random.seed(7)

def png(path, w, h, c1, c2):
    rows = bytearray()
    for y in range(h):
        rows.append(0)
        for x in range(w):
            t = (x / w + y / h) / 2
            rows += bytes(int(a + (b - a) * t) for a, b in zip(c1, c2))
    def chunk(tag, data):
        c = struct.pack('>I', len(data)) + tag + data
        return c + struct.pack('>I', zlib.crc32(tag + data))
    data = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) \
        + chunk(b'IDAT', zlib.compress(bytes(rows), 9)) + chunk(b'IEND', b'')
    with open(path, 'wb') as f: f.write(data)

shutil.rmtree(ROOT, ignore_errors=True)
os.makedirs(os.path.join(ROOT, 'Journal')); os.makedirs(os.path.join(ROOT, 'Photos'))
os.makedirs(os.path.join(ROOT, 'templates'))
PALETTE = [((217,161,50),(21,35,61)), ((120,170,200),(240,230,200)), ((90,140,90),(230,240,190)),
           ((200,100,90),(250,210,150)), ((60,70,110),(180,150,200)), ((230,200,120),(255,250,235))]
photos = []
for i, (a, b) in enumerate(PALETTE * 2):
    name = f'fictif-{i + 1:02d}.png'
    png(os.path.join(ROOT, 'Photos', name), 480, 320, a, b); photos.append(name)

TEXTS = [
 ("Une longue marche au bord de l’eau.", "Le vent était tombé, la lumière rasante. On a pris le temps de ne rien dire."),
 ("Café avec une vieille amie.", "Deux heures sont passées sans qu’on s’en aperçoive. Elle rit toujours de la même façon."),
 ("Journée studieuse, presque trop calme.", "J’ai terminé le dossier et rangé le bureau. Ce soir, soupe et lecture."),
 ("Le marché du dimanche.", "Des mandarines, du pain au levain, un bouquet de renoncules. Le vendeur de fromages m’a reconnu."),
 ("Il a neigé cette nuit.", "Tout est silencieux ce matin. Les enfants du quartier ont fait un bonhomme de neige borgne."),
 ("Rien de spécial, et c’est bien.", "Un jour ordinaire, tranquille. Parfois c’est exactement ce qu’il faut."),
 ("Répétition de la chorale.", "On a enfin tenu le canon jusqu’au bout sans se perdre. Un petit bonheur partagé."),
 ("Retour tardif, étoiles claires.", "Le ciel était dégagé. J’ai reconnu Orion au-dessus du toit de la grange."),
]
TAGS = ['famille', 'marche', 'amis', 'lecture', 'cuisine', 'musique', 'voyage']
MOODS = ['Serein', 'Joyeux', 'Fatigué', 'Tendu', 'Triste']
HABITS = ['Japonais', 'Reiki', 'Méditation']
PLACES = [(50.63107, 5.57477), (50.84661, 4.35279), (48.85837, 2.29448), (43.29695, 5.38107)]

def frontmatter(d, rnd):
    mood = rnd.choice(MOODS) if rnd.random() < .7 else ''
    energy = str(rnd.randint(2, 9)) if rnd.random() < .7 else ''
    habits = [h for h in HABITS if rnd.random() < .5]
    out = f'---\ndate created: {d}\ntags: journal\nhumeur: {mood}\nénergie: {energy}\n'
    if habits: out += 'habitudes:\n' + ''.join(f'  - {h}\n' for h in habits)
    return out + '---\n'

def moment(rnd, idx, d, with_place):
    h, m = rnd.randint(7, 21), rnd.randint(0, 59)
    title, body = rnd.choice(TEXTS)
    out = f'<!-- carnet-mobile:capture:{rnd.getrandbits(128):032x} -->\n### {h:02d}:{m:02d}\n\n{title} {body}\n\n'
    if rnd.random() < .5: out += ' '.join('#' + t for t in rnd.sample(TAGS, rnd.randint(1, 2))) + '\n\n'
    for k in range(rnd.choice([0, 0, 1, 1, 2, 3])):
        out += f'![[{rnd.choice(photos)}]]\n\n'
    if with_place:
        lat, lon = rnd.choice(PLACES); out += f'[Lieu](geo:{lat:.5f},{lon:.5f})\n\n'
    return out + '<!-- /carnet-mobile:capture -->\n'

end = datetime.date(2026, 12, 20)
n = many or 45
day = end
count = 0
while count < n:
    rnd = random.Random(day.toordinal())
    if many or rnd.random() < .75:
        d = day.isoformat()
        text = frontmatter(d, rnd) + f'<< [[{(day - datetime.timedelta(1)).isoformat()}|Hier]] >>\n\n### Un Petit bonheur\n\n### En vrac\n'
        if rnd.random() < .85:
            for i in range(rnd.choice([1, 1, 2, 3])):
                text += '\n' + moment(rnd, i, d, rnd.random() < .3)
        with open(os.path.join(ROOT, 'Journal', d + '.md'), 'w') as f: f.write(text)
        count += 1
    day -= datetime.timedelta(1)

def put(name, content):
    with open(os.path.join(ROOT, 'Journal', name), 'w') as f: f.write(content)
# Cas particuliers (écrasent la journée générée si la date coïncide).
put('2026-12-21.md', frontmatter('2026-12-21', random.Random(1)).replace('humeur: ', 'humeur: Joyeux') +
    '\n### Un Petit bonheur\n\nUn chocolat chaud en regardant la pluie.\n\n### En vrac\n')
put('2026-12-19.md', '---\ndate created: <% tp.file.title %>\nhumeur: \nénergie: \n---\n<< [[<% moment(tp.file.title).subtract(1, "d").format("YYYY-MM-DD") %>|Hier]] >>\n\n### Un Petit bonheur\n\n### En vrac\n')
put('2026-12-17.md', '# Une note écrite à la main\n\nLe **texte** a un [lien](https://exemple.invalid) et un [[Autre note|alias]].\n\n- une liste\n- avec deux lignes\n\n![Un souvenir lointain](Photos/fictif-03.png)\n\n```\n![[ne-doit-pas-apparaitre.png]]\n```\n')
put('2026-12-18 2.md', 'Copie de conflit : ne doit pas apparaître comme journée.\n')
put('2025-12-21.md', '---\nhumeur: Serein\n---\nUn an plus tôt : une promenade sous la pluie fine.\n\n![[fictif-02.png]]\n')
with open(os.path.join(ROOT, 'templates', 'Daily Template.md'), 'w') as f:
    f.write('---\ndate created: <% tp.file.title %>\ntags: journal\nhumeur: \nénergie: \n---\n\n### Un Petit bonheur\n\n### En vrac\n')
print('Coffre fictif :', os.path.abspath(ROOT), '-', len(os.listdir(os.path.join(ROOT, 'Journal'))), 'notes')
