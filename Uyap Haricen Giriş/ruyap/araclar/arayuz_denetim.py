# Arayüz denetimi (01.12.2026): DESIGN.md'deki denetlenebilir kuralları uyap_core/enjekte altında arar.
# Yalnız rapor verir, kodu değiştirmez.
# Çalıştırma (ruyap klasöründen): python araclar/arayuz_denetim.py [--yalniz-yeni <git-ref>]
#   --yalniz-yeni HEAD : yalnız o sürümden beri eklenen satırları denetler (eski kodun bulgularını gizler).
# Çıkış kodu: bulgu varsa 1, yoksa 0.
import os, re, sys, subprocess

KOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "uyap_core", "enjekte")
# armonia-renk.css UYAP stilinden araclar/renk_uret.py ile üretilir; elle düzenlenmez, denetlenmez.
ATLA = {"armonia-renk.css", "simge.css"}  # simge.css: araclar/simge_uret.mjs ile üretilir

KURALLAR = [
    ("hareket", "transition: all (yalnız gereken özellikleri yaz)", re.compile(r"transition\s*:\s*all\b")),
    ("hareket", "scale(0) ile belirme (scale(.95) + opacity kullan)", re.compile(r"scale\(\s*0\s*\)")),
    ("hareket", "ease-in eğrisi (beliren / kaybolan için --cu-ease-out)", re.compile(r"\bease-in\b(?!-out)")),
    ("hareket", "keyframes animasyon süresi 300 ms'den uzun (yükleme halkası hariç)",
     re.compile(r"animation\s*:\s*(?!cu-don)[\w-]+\s+(0?\.[3-9]\d*s|[1-9][\d.]*s|[3-9]\d\dms|\d{4,}ms)")),
]
# Düğme metninde kullanılmayan fiiller (DESIGN.md › Metin). Yalnız düğme olduğu belli satırlarda aranır.
DUGME_SATIRI = re.compile(r"e\('button'|dugme\(|sinif:\s*'i-d")
DUGME_METNI = re.compile(r"metin:\s*'([^']*)'|dugme\(\s*'([^']*)'")
# Kullanıcının bilerek koruduğu adlar (01.12.2026: "Eski düğme adları devam etsin").
IZINLI_METIN = {"Taraf bilgilerini güncelle", "Tebligat bilgilerini güncelle", "Onaydan geri çek"}
YASAK_FIIL = re.compile(r"(?<![\wçğıöşü])(güncelle|tara|oku|çek|eşleştir)(?![\wçğıöşü])", re.IGNORECASE)


def eklenen_satirlar(ref):
    """git diff'te eklenen satırların (dosya, satır no) kümesi."""
    cikti = subprocess.run(["git", "diff", "-U0", ref, "--", "uyap_core/enjekte"], capture_output=True, text=True,
                           encoding="utf-8", cwd=os.path.join(KOK, "..", "..")).stdout
    kume, dosya, no = set(), None, 0
    for s in cikti.splitlines():
        if s.startswith("+++ "):
            dosya = os.path.basename(s[6:])
        elif s.startswith("@@"):
            no = int(re.search(r"\+(\d+)", s).group(1))
        elif s.startswith("+") and not s.startswith("+++"):
            kume.add((dosya, no)); no += 1
        elif not s.startswith("-"):
            no += 1
    return kume


def main():
    sadece = None
    if "--yalniz-yeni" in sys.argv:
        sadece = eklenen_satirlar(sys.argv[sys.argv.index("--yalniz-yeni") + 1])
    bulgular = []
    for ad in sorted(os.listdir(KOK)):
        if not ad.endswith((".js", ".css")) or ad in ATLA:
            continue
        with open(os.path.join(KOK, ad), encoding="utf-8") as f:
            for no, satir in enumerate(f, 1):
                if sadece is not None and (ad, no) not in sadece:
                    continue
                for tur, aciklama, desen in KURALLAR:
                    if desen.search(satir):
                        bulgular.append((tur, ad, no, aciklama, satir.strip()[:110]))
                if DUGME_SATIRI.search(satir):
                    for m in DUGME_METNI.finditer(satir):
                        metin = m.group(1) or m.group(2) or ""
                        if YASAK_FIIL.search(metin) and metin not in IZINLI_METIN:
                            bulgular.append(("metin", ad, no, "düğme metninde sözlük dışı fiil: " + metin[:50], ""))
    turler = {}
    for b in bulgular:
        turler[b[0]] = turler.get(b[0], 0) + 1
    for tur, ad, no, aciklama, alinti in bulgular:
        print(f"[{tur}] {ad}:{no}  {aciklama}" + (f"\n        {alinti}" if alinti else ""))
    print("\nToplam: %d bulgu %s" % (len(bulgular), turler or ""))
    return 1 if bulgular else 0


if __name__ == "__main__":
    sys.exit(main())
