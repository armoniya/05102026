//! PDF'ten metin çıkarma, yazı tipi kodlamasıyla (29.11.2026; plan: haciz talebi takibi, 2. aşama "banka cevabı PDF
//! metni"). Saf modül: UYAP, veritabanı ve dış kitaplık yok.
//!
//! Neden gerekti: `icra_tebligat::pdf_govde_metni` içerik akışındaki dizgileri Windows-1254 sayıp art arda ekler.
//! UYAP'ın kendi küçük PDF'lerinde (tebligat zarfı, mahrumiyet evrakı) bu yeter; ama
//!   • SGK haciz ekleme raporunda Türkçe harfler yazı tipinin `/Differences` tablosuyla 1–31 arası kodlara konmuştur
//!     ("İcra" → `\22cra`): kaba okuyucu İ, ı, ş, ğ harflerini kaybeder;
//!   • banka cevaplarında (KEP ile gelen PDF'ler) metin çoğu zaman iki baytlık kodlarla ve `/ToUnicode` eşlemesiyle
//!     yazılır, nesneler sıkıştırılmış nesne akışlarındadır (`/ObjStm`): kaba okuyucu hiçbir şey okuyamaz.
//!
//! Bu modül küçük bir PDF okuyucusudur; yalnız metin için gerekeni yapar:
//!   1. Nesneler: dosya `N G obj` kalıbıyla taranır (çapraz başvuru tablosu okunmaz; bozuk tabloya dayanıklı), nesne
//!      akışlarının içindekiler eklenir. Akışlar: FlateDecode (+ PNG öngörücü), ASCIIHex, ASCII85.
//!   2. Sayfalar: katalog → sayfa ağacı (kaynaklar miras alınır); katalog yoksa `/Type /Page` nesneleri.
//!   3. Yazı tipi: `/ToUnicode` (bfchar / bfrange) varsa o; yoksa basit yazı tipinde taban kodlama (WinAnsi, MacRoman
//!      ya da Type1 yazı tiplerinin "standart kodlaması") + `/Differences` (glif adı → harf). Eşlemesi olmayan iki
//!      baytlı yazı tipinin metni okunamaz (taranmış / gömülü tabloya dayanan belgeler).
//!   4. İçerik: metin işleçleri (Tf, Td, TD, Tm, T*, Tj, TJ, ', ") ve q / Q / cm / Do (form nesneleri). Konum izlenir:
//!      satır değişince satır sonu, aynı satırda harf genişliklerinden büyük boşlukta boşluk konur.
//!
//! Sonuç "okunabilir düz metin"dir: sözcükler ve satırlar doğru, sütunlu sayfalarda sıra akıştaki sıradır.
//!
//! Belgeler dışarıdan gelir (banka cevapları): okuyucu bozuk ya da kötü niyetli dosyada çökmemeli, belleği
//! tüketmemelidir. Sınırlar: açılan akış en çok [`AKIS_SINIRI`] bayt (sıkıştırma bombası), çıkan metin en çok
//! [`METIN_SINIRI`] bayt, iç içe nesne 64, form nesnesi 5, sayfa 5.000; sayılar taşmasız işlenir. İŞLEM de sınırlıdır:
//! belge başına çözülen sözdizimi düğümü ([`DUGUM_SINIRI`]), tek nesnedeki düğüm ([`NESNE_DUGUM_SINIRI`]: dev dizi
//! belleği doldurmasın), yorumlanan işleç ([`ISLEC_SINIRI`]: iç içe form nesneleriyle çoğaltılan içerik) ve yazı tipi
//! eşlemesi girdisi ([`ESLEME_SINIRI`]). Sınır aşılırsa o ana dek çıkan metin döner.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::sync::OnceLock;

/// Bir akışın açılmış hâli en çok bu kadar bayt olabilir (fazlası okunmaz).
const AKIS_SINIRI: u64 = 64 * 1024 * 1024;
/// Çıkarılan metnin üst sınırı (bayt): tek kodu uzun dizgiye çeviren eşlemeyle şişirilmiş belgeye karşı.
const METIN_SINIRI: usize = 4 * 1024 * 1024;
/// PNG öngörücüsünde satır genişliğinin üst sınırı (bayt).
const SATIR_SINIRI: usize = 1 << 20;
/// Bir belgede çözülen sözdizimi düğümü (sayı, ad, dizgi, dizi, sözlük, işleç) üst sınırı: işlem süresini sınırlar.
const DUGUM_SINIRI: usize = 30_000_000;
/// Tek bir nesnedeki (ya da içerik akışındaki tek işlenendeki) düğüm üst sınırı: belleği sınırlar (≈ 20 MB).
const NESNE_DUGUM_SINIRI: usize = 400_000;
/// İçerik akışlarında yorumlanan işleç üst sınırı (form nesneleri dahil).
const ISLEC_SINIRI: usize = 5_000_000;
/// Bir yazı tipinin kod → metin ve genişlik tablolarındaki girdi üst sınırı.
const ESLEME_SINIRI: usize = 200_000;

thread_local! {
    /// Bu iş parçacığında çözülmekte olan belgenin kalan düğüm bütçesi ([`metin`] başında dolar) ve işlenmekte olan
    /// nesnenin kalan düğüm bütçesi. Belge tek iş parçacığında, eşzamanlı (sync) çözülür.
    static DUGUM_KALAN: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
    static NESNE_KALAN: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
}

/// Bütçeden bir düğüm düşer; bütçe bittiyse `false`.
fn dugum_harca(ust_duzey: bool) -> bool {
    let harca = |hucre: &std::cell::Cell<usize>| match hucre.get() {
        0 => false,
        n => {
            hucre.set(n - 1);
            true
        }
    };
    if ust_duzey {
        NESNE_KALAN.with(|k| k.set(NESNE_DUGUM_SINIRI));
    }
    DUGUM_KALAN.with(harca) && NESNE_KALAN.with(harca)
}

/// PDF nesnesi.
#[derive(Debug, Clone, PartialEq)]
enum N {
    Bos,
    Mantik(bool),
    Sayi(f64),
    Ad(String),
    Dize(Vec<u8>),
    Dizi(Vec<N>),
    Sozluk(BTreeMap<String, N>),
    /// Dolaylı başvuru (`n g R`): nesne numarası.
    Atif(u32),
    /// Akış: sözlüğü ve dosyadaki bayt aralığı.
    Akis(BTreeMap<String, N>, usize, usize),
    /// İçerik akışındaki işleç ya da tanınmayan sözcük.
    Islec(String),
}

fn bosluk_mu(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}

fn ayirac_mi(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

/// "12", "-3.5", "+.5", "4." → sayı.
fn sayi_coz(s: &[u8]) -> Option<f64> {
    if s.is_empty() || s.len() > 24 {
        return None;
    }
    let govde = if matches!(s[0], b'+' | b'-') { &s[1..] } else { s };
    if govde.is_empty() || !govde.iter().all(|c| c.is_ascii_digit() || *c == b'.') || govde.iter().filter(|c| **c == b'.').count() > 1 || !govde.iter().any(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(s).ok()?.trim_start_matches('+').parse::<f64>().ok().or_else(|| {
        // "4." ve ".5" biçimleri
        let t = String::from_utf8_lossy(s).trim_start_matches('+').to_string();
        format!("{}0", t).parse().ok().or_else(|| format!("0{}", t).parse().ok())
    })
}

/// Sözdizimi okuyucu (nesne ve içerik akışı ortak).
struct Oku<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Oku<'a> {
    fn gec(&mut self) {
        while self.i < self.b.len() {
            let c = self.b[self.i];
            if bosluk_mu(c) {
                self.i += 1;
            } else if c == b'%' {
                while self.i < self.b.len() && !matches!(self.b[self.i], b'\n' | b'\r') {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }

    fn sozcuk(&mut self) -> &'a [u8] {
        let bas = self.i;
        while self.i < self.b.len() && !bosluk_mu(self.b[self.i]) && !ayirac_mi(self.b[self.i]) {
            self.i += 1;
        }
        &self.b[bas..self.i]
    }

    fn dize(&mut self) -> Vec<u8> {
        // self.i '(' üzerinde
        self.i += 1;
        let (mut cikti, mut derinlik) = (Vec::new(), 1usize);
        while self.i < self.b.len() {
            let c = self.b[self.i];
            self.i += 1;
            match c {
                b'(' => {
                    derinlik += 1;
                    cikti.push(c);
                }
                b')' => {
                    derinlik -= 1;
                    if derinlik == 0 {
                        break;
                    }
                    cikti.push(c);
                }
                b'\\' => {
                    let Some(&k) = self.b.get(self.i) else { break };
                    self.i += 1;
                    match k {
                        b'n' => cikti.push(b'\n'),
                        b'r' => cikti.push(b'\r'),
                        b't' => cikti.push(b'\t'),
                        b'b' => cikti.push(8),
                        b'f' => cikti.push(12),
                        b'0'..=b'7' => {
                            let mut v = (k - b'0') as u32;
                            for _ in 0..2 {
                                match self.b.get(self.i) {
                                    Some(&d) if (b'0'..=b'7').contains(&d) => {
                                        v = v * 8 + (d - b'0') as u32;
                                        self.i += 1;
                                    }
                                    _ => break,
                                }
                            }
                            cikti.push((v & 0xFF) as u8);
                        }
                        b'\r' => {
                            if self.b.get(self.i) == Some(&b'\n') {
                                self.i += 1;
                            }
                        }
                        b'\n' => {}
                        baska => cikti.push(baska),
                    }
                }
                _ => cikti.push(c),
            }
        }
        cikti
    }

    fn onaltili(&mut self) -> Vec<u8> {
        // self.i '<' üzerinde
        self.i += 1;
        let mut rakamlar = Vec::new();
        while self.i < self.b.len() {
            let c = self.b[self.i];
            self.i += 1;
            if c == b'>' {
                break;
            }
            if let Some(d) = (c as char).to_digit(16) {
                rakamlar.push(d as u8);
            }
        }
        if rakamlar.len() % 2 == 1 {
            rakamlar.push(0);
        }
        rakamlar.chunks(2).map(|p| p[0] * 16 + p[1]).collect()
    }

    fn ad(&mut self) -> String {
        // self.i '/' üzerinde
        self.i += 1;
        let ham = self.sozcuk();
        let mut cikti = Vec::with_capacity(ham.len());
        let mut k = 0;
        while k < ham.len() {
            if ham[k] == b'#' && k + 2 < ham.len() {
                if let (Some(a), Some(b)) = (ham.get(k + 1).and_then(|c| (*c as char).to_digit(16)), ham.get(k + 2).and_then(|c| (*c as char).to_digit(16))) {
                    cikti.push((a * 16 + b) as u8);
                    k += 3;
                    continue;
                }
            }
            cikti.push(ham[k]);
            k += 1;
        }
        String::from_utf8_lossy(&cikti).into_owned()
    }

    /// Sıradaki nesne; veri bittiyse `None`.
    fn nesne(&mut self, derinlik: usize) -> Option<N> {
        self.gec();
        if self.i >= self.b.len() || derinlik > 64 || !dugum_harca(derinlik == 0) {
            return None;
        }
        let c = self.b[self.i];
        match c {
            b'<' if self.b.get(self.i + 1) == Some(&b'<') => {
                self.i += 2;
                let mut s = BTreeMap::new();
                loop {
                    self.gec();
                    if self.i >= self.b.len() {
                        break;
                    }
                    if self.b[self.i] == b'>' {
                        self.i += if self.b.get(self.i + 1) == Some(&b'>') { 2 } else { 1 };
                        break;
                    }
                    match self.nesne(derinlik + 1)? {
                        N::Ad(anahtar) => {
                            let deger = self.nesne(derinlik + 1)?;
                            s.insert(anahtar, deger);
                        }
                        _ => continue, // bozuk anahtar: atlanır
                    }
                }
                Some(N::Sozluk(s))
            }
            b'<' => Some(N::Dize(self.onaltili())),
            b'(' => Some(N::Dize(self.dize())),
            b'[' => {
                self.i += 1;
                let mut d = Vec::new();
                loop {
                    self.gec();
                    if self.i >= self.b.len() {
                        break;
                    }
                    if self.b[self.i] == b']' {
                        self.i += 1;
                        break;
                    }
                    d.push(self.nesne(derinlik + 1)?);
                }
                Some(N::Dizi(d))
            }
            b'/' => Some(N::Ad(self.ad())),
            b'>' | b']' | b')' | b'{' | b'}' => {
                self.i += 1;
                Some(N::Bos)
            }
            _ => {
                let s = self.sozcuk();
                if s.is_empty() {
                    self.i += 1;
                    return Some(N::Bos);
                }
                if let Some(x) = sayi_coz(s) {
                    // "n g R": dolaylı başvuru
                    if x >= 0.0 && x.fract() == 0.0 && s.iter().all(u8::is_ascii_digit) {
                        let kayit = self.i;
                        self.gec();
                        let s2 = self.sozcuk();
                        if !s2.is_empty() && s2.len() <= 5 && s2.iter().all(u8::is_ascii_digit) {
                            self.gec();
                            if self.b.get(self.i) == Some(&b'R') && self.b.get(self.i + 1).is_none_or(|c| bosluk_mu(*c) || ayirac_mi(*c)) {
                                self.i += 1;
                                return Some(N::Atif(x as u32));
                            }
                        }
                        self.i = kayit;
                    }
                    return Some(N::Sayi(x));
                }
                Some(match s {
                    b"true" => N::Mantik(true),
                    b"false" => N::Mantik(false),
                    b"null" => N::Bos,
                    _ => N::Islec(String::from_utf8_lossy(s).into_owned()),
                })
            }
        }
    }
}

fn bul(veri: &[u8], aranan: &[u8], bas: usize) -> Option<usize> {
    if bas >= veri.len() || aranan.is_empty() {
        return None;
    }
    veri[bas..].windows(aranan.len()).position(|w| w == aranan).map(|i| bas + i)
}

// ── Akış çözme ───────────────────────────────────────────────────────────────

fn flate(veri: &[u8]) -> Option<Vec<u8>> {
    let mut cikti = Vec::new();
    // Kuyruğu bozuk akışta o ana dek açılan kısım kullanılır. Açılan veri sınırlıdır (sıkıştırma bombası).
    let _ = flate2::read::ZlibDecoder::new(veri).take(AKIS_SINIRI).read_to_end(&mut cikti);
    if cikti.is_empty() {
        let _ = flate2::read::DeflateDecoder::new(veri).take(AKIS_SINIRI).read_to_end(&mut cikti);
    }
    (!cikti.is_empty()).then_some(cikti)
}

fn ascii85(veri: &[u8]) -> Vec<u8> {
    let (mut cikti, mut grup, mut n) = (Vec::new(), 0u32, 0usize);
    for &c in veri {
        match c {
            b'~' => break,
            b'z' if n == 0 => cikti.extend_from_slice(&[0, 0, 0, 0]),
            b'!'..=b'u' => {
                grup = grup.wrapping_mul(85).wrapping_add((c - b'!') as u32);
                n += 1;
                if n == 5 {
                    cikti.extend_from_slice(&grup.to_be_bytes());
                    (grup, n) = (0, 0);
                }
            }
            _ => {}
        }
    }
    if n > 1 {
        for _ in n..5 {
            grup = grup.wrapping_mul(85).wrapping_add(84);
        }
        cikti.extend_from_slice(&grup.to_be_bytes()[..n - 1]);
    }
    cikti
}

/// PNG öngörücüsünü geri alır (Predictor ≥ 10): her satırın ilk baytı süzgeç türüdür.
fn png_ongorucu(veri: &[u8], sutun: usize, bpp: usize) -> Vec<u8> {
    let satir = sutun + 1;
    let mut cikti = Vec::with_capacity(veri.len());
    let mut onceki = vec![0u8; sutun];
    for parca in veri.chunks(satir) {
        if parca.len() < 2 {
            break;
        }
        let (tur, ham) = (parca[0], &parca[1..]);
        let mut simdi = vec![0u8; sutun];
        for k in 0..ham.len().min(sutun) {
            let sol = if k >= bpp { simdi[k - bpp] } else { 0 };
            let ust = onceki[k];
            let capraz = if k >= bpp { onceki[k - bpp] } else { 0 };
            simdi[k] = ham[k].wrapping_add(match tur {
                1 => sol,
                2 => ust,
                3 => ((sol as u16 + ust as u16) / 2) as u8,
                4 => {
                    let (a, b, c) = (sol as i32, ust as i32, capraz as i32);
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc {
                        sol
                    } else if pb <= pc {
                        ust
                    } else {
                        capraz
                    }
                }
                _ => 0,
            });
        }
        cikti.extend_from_slice(&simdi[..ham.len().min(sutun)]);
        onceki = simdi;
    }
    cikti
}

// ── Belge ────────────────────────────────────────────────────────────────────

struct Belge<'a> {
    pdf: &'a [u8],
    nesneler: HashMap<u32, N>,
}

static BOS: N = N::Bos;

fn ad_degeri(n: &N) -> Option<&str> {
    match n {
        N::Ad(a) => Some(a.as_str()),
        _ => None,
    }
}

fn sayi_degeri(n: &N) -> Option<f64> {
    match n {
        N::Sayi(x) => Some(*x),
        _ => None,
    }
}

impl<'a> Belge<'a> {
    fn oku(pdf: &'a [u8]) -> Belge<'a> {
        static R: OnceLock<regex::bytes::Regex> = OnceLock::new();
        let desen = R.get_or_init(|| regex::bytes::Regex::new(r"(?-u)(\d{1,9})[ \t\r\n]+(\d{1,5})[ \t\r\n]+obj\b").expect("geçerli desen"));
        let mut nesneler: HashMap<u32, N> = HashMap::new();
        let mut atla = 0usize; // son akışın bittiği yer: akış verisinin içindeki rastlantısal "N G obj" sayılmaz
        for m in desen.captures_iter(pdf) {
            let tam = m.get(0).unwrap();
            if tam.start() < atla {
                continue;
            }
            // Numaradan önce rakam olmamalı ("12 0 obj" içindeki "2 0 obj" gibi).
            if tam.start() > 0 && pdf[tam.start() - 1].is_ascii_digit() {
                continue;
            }
            let Some(no) = std::str::from_utf8(&m[1]).ok().and_then(|s| s.parse::<u32>().ok()) else { continue };
            let mut o = Oku { b: pdf, i: tam.end() };
            let Some(n) = o.nesne(0) else { continue };
            o.gec();
            if let N::Sozluk(s) = &n {
                if pdf[o.i.min(pdf.len())..].starts_with(b"stream") {
                    let mut bas = o.i + 6;
                    if pdf.get(bas) == Some(&b'\r') {
                        bas += 1;
                    }
                    if pdf.get(bas) == Some(&b'\n') {
                        bas += 1;
                    }
                    // Uzunluk doğrudan yazılıysa ve ardından "endstream" geliyorsa o; değilse "endstream" aranır.
                    let uzunluk = s.get("Length").and_then(sayi_degeri).and_then(|x| bas.checked_add(x as usize));
                    let son = uzunluk
                        .filter(|son| *son <= pdf.len() && bul(pdf, b"endstream", *son).is_some_and(|k| k - son <= 4))
                        .or_else(|| {
                            bul(pdf, b"endstream", bas).map(|mut k| {
                                while k > bas && matches!(pdf[k - 1], b'\r' | b'\n') {
                                    k -= 1;
                                }
                                k
                            })
                        })
                        .unwrap_or(pdf.len());
                    atla = son;
                    nesneler.insert(no, N::Akis(s.clone(), bas, son));
                    continue;
                }
            }
            nesneler.insert(no, n);
        }
        let mut belge = Belge { pdf, nesneler };
        // Nesne akışları: içlerindeki nesneler (üst düzeyde aynı numara varsa o geçerlidir).
        let akislar: Vec<N> = belge.nesneler.values().filter(|n| matches!(n, N::Akis(s, _, _) if s.get("Type").and_then(ad_degeri) == Some("ObjStm"))).cloned().collect();
        for a in akislar {
            let N::Akis(s, _, _) = &a else { continue };
            let Some(ic) = belge.akis_coz(&a) else { continue };
            let adet = s.get("N").map(|n| belge.coz(n)).and_then(sayi_degeri).unwrap_or(0.0) as usize;
            let ilk = s.get("First").map(|n| belge.coz(n)).and_then(sayi_degeri).unwrap_or(0.0) as usize;
            let mut o = Oku { b: &ic, i: 0 };
            let mut ciftler = Vec::new();
            for _ in 0..adet.min(100_000) {
                match (o.nesne(0), o.nesne(0)) {
                    (Some(N::Sayi(no)), Some(N::Sayi(ofset))) => ciftler.push((no as u32, ofset as usize)),
                    _ => break,
                }
            }
            for (no, ofset) in ciftler {
                let Some(yer) = ilk.checked_add(ofset).filter(|y| *y < ic.len()) else { continue };
                let mut o = Oku { b: &ic, i: yer };
                if let Some(n) = o.nesne(0) {
                    belge.nesneler.entry(no).or_insert(n);
                }
            }
        }
        belge
    }

    /// Dolaylı başvuruyu izler.
    fn coz<'b>(&'b self, n: &'b N) -> &'b N {
        let mut simdi = n;
        for _ in 0..24 {
            match simdi {
                N::Atif(no) => simdi = self.nesneler.get(no).unwrap_or(&BOS),
                _ => return simdi,
            }
        }
        &BOS
    }

    fn sozluk<'b>(&'b self, n: &'b N) -> Option<&'b BTreeMap<String, N>> {
        match self.coz(n) {
            N::Sozluk(s) | N::Akis(s, _, _) => Some(s),
            _ => None,
        }
    }

    /// Akışın çözülmüş içeriği; desteklenmeyen süzgeçte `None`.
    fn akis_coz(&self, n: &N) -> Option<Vec<u8>> {
        let N::Akis(s, bas, son) = self.coz(n) else { return None };
        let mut veri = self.pdf.get(*bas..*son)?.to_vec();
        let suzgecler: Vec<String> = match s.get("Filter").map(|f| self.coz(f)) {
            Some(N::Ad(a)) => vec![a.clone()],
            Some(N::Dizi(d)) => d.iter().filter_map(|x| ad_degeri(self.coz(x)).map(str::to_string)).collect(),
            _ => Vec::new(),
        };
        let parm = match s.get("DecodeParms").map(|p| self.coz(p)) {
            Some(N::Dizi(d)) => d.first().and_then(|x| self.sozluk(x)),
            Some(N::Sozluk(p)) => Some(p),
            _ => None,
        };
        for f in &suzgecler {
            veri = match f.as_str() {
                "FlateDecode" | "Fl" => {
                    let acik = flate(&veri)?;
                    let ongorucu = parm.and_then(|p| p.get("Predictor")).map(|x| self.coz(x)).and_then(sayi_degeri).unwrap_or(1.0) as usize;
                    if ongorucu >= 10 {
                        let al = |ad: &str, vars: f64| parm.and_then(|p| p.get(ad)).map(|x| self.coz(x)).and_then(sayi_degeri).unwrap_or(vars) as usize;
                        let (sutun, renk, bit) = (al("Columns", 1.0), al("Colors", 1.0), al("BitsPerComponent", 8.0));
                        let bpp = renk.saturating_mul(bit).div_ceil(8).max(1);
                        let satir = sutun.saturating_mul(renk).saturating_mul(bit).div_ceil(8).max(1);
                        // Akla yatkın olmayan genişlik (bozuk / kötü niyetli sözlük): öngörücü uygulanmaz.
                        if satir > SATIR_SINIRI || bpp > satir {
                            return None;
                        }
                        png_ongorucu(&acik, satir, bpp)
                    } else {
                        acik
                    }
                }
                "ASCIIHexDecode" | "AHx" => Oku { b: &[b"<".as_slice(), &veri].concat(), i: 0 }.onaltili(),
                "ASCII85Decode" | "A85" => ascii85(&veri),
                _ => return None, // görüntü süzgeçleri (DCT, JPX, CCITT …) ve LZW: metin akışı değildir
            };
        }
        Some(veri)
    }
}

// ── Yazı tipi ────────────────────────────────────────────────────────────────

/// Bir yazı tipinin kod → metin eşlemesi ve harf genişlikleri (binde bir birim).
#[derive(Debug, Default)]
struct Yazi {
    /// Kodlar iki bayt mı (Type0 / CID).
    cift: bool,
    harita: HashMap<u32, String>,
    genislik: HashMap<u32, f64>,
    varsayilan: f64,
}

/// Basit yazı tipinin taban kodlaması.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Taban {
    WinAnsi,
    MacRoman,
    /// Adobe StandardEncoding: kodlaması yazılmamış Type1 yazı tiplerinin (Helvetica, Times …) yerleşik tablosu.
    Standart,
}

/// StandardEncoding'in ASCII'den ayrılan kodları. Bir banka cevabında "ı" 0xF5, kesme işareti 0xA9 koduyla geliyordu:
/// WinAnsi sayılınca "õ" ve "©" çıkıyordu.
const STANDART: &[(u8, &str)] = &[
    (0x27, "’"), (0x60, "‘"), (0xA1, "¡"), (0xA2, "¢"), (0xA3, "£"), (0xA4, "/"), (0xA5, "¥"), (0xA6, "ƒ"), (0xA7, "§"), (0xA8, "¤"),
    (0xA9, "'"), (0xAA, "“"), (0xAB, "«"), (0xAC, "‹"), (0xAD, "›"), (0xAE, "fi"), (0xAF, "fl"), (0xB1, "–"), (0xB2, "†"), (0xB3, "‡"),
    (0xB4, "·"), (0xB6, "¶"), (0xB7, "•"), (0xB8, "‚"), (0xB9, "„"), (0xBA, "”"), (0xBB, "»"), (0xBC, "…"), (0xBD, "‰"), (0xBF, "¿"),
    (0xC1, "`"), (0xC2, "´"), (0xC3, "ˆ"), (0xC4, "˜"), (0xC5, "¯"), (0xC6, "˘"), (0xC7, "˙"), (0xC8, "¨"), (0xCA, "˚"), (0xCB, "¸"),
    (0xCD, "˝"), (0xCE, "˛"), (0xCF, "ˇ"), (0xD0, "—"), (0xE1, "Æ"), (0xE3, "ª"), (0xE8, "Ł"), (0xE9, "Ø"), (0xEA, "Œ"), (0xEB, "º"),
    (0xF1, "æ"), (0xF5, "ı"), (0xF8, "ł"), (0xF9, "ø"), (0xFA, "œ"), (0xFB, "ß"),
];

fn taban_tablosu(t: Taban) -> HashMap<u32, String> {
    let mut h = HashMap::new();
    match t {
        Taban::WinAnsi | Taban::MacRoman => {
            let kodlama = if t == Taban::WinAnsi { encoding_rs::WINDOWS_1252 } else { encoding_rs::MACINTOSH };
            for kod in 32u32..256 {
                let bayt = [kod as u8];
                let (s, _, hatali) = kodlama.decode(&bayt);
                if !hatali && !s.chars().all(char::is_control) {
                    h.insert(kod, s.into_owned());
                }
            }
        }
        Taban::Standart => {
            for kod in 32u32..127 {
                h.insert(kod, (kod as u8 as char).to_string());
            }
            for (kod, s) in STANDART {
                h.insert(*kod as u32, s.to_string());
            }
        }
    }
    h
}

/// Glif adı → harf (Adobe glif listesinin Türkçe ve Latin-1 için gereken bölümü; `uniXXXX` / `uXXXX` biçimleri de).
fn glif(ad: &str) -> Option<String> {
    const TABLO: &[(&str, char)] = &[
        ("space", ' '), ("nbspace", ' '), ("nonbreakingspace", ' '), ("exclam", '!'), ("quotedbl", '"'), ("numbersign", '#'), ("dollar", '$'),
        ("percent", '%'), ("ampersand", '&'), ("quotesingle", '\''), ("parenleft", '('), ("parenright", ')'), ("asterisk", '*'), ("plus", '+'),
        ("comma", ','), ("hyphen", '-'), ("minus", '-'), ("sfthyphen", '-'), ("period", '.'), ("slash", '/'), ("zero", '0'), ("one", '1'),
        ("two", '2'), ("three", '3'), ("four", '4'), ("five", '5'), ("six", '6'), ("seven", '7'), ("eight", '8'), ("nine", '9'), ("colon", ':'),
        ("semicolon", ';'), ("less", '<'), ("equal", '='), ("greater", '>'), ("question", '?'), ("at", '@'), ("bracketleft", '['),
        ("backslash", '\\'), ("bracketright", ']'), ("asciicircum", '^'), ("underscore", '_'), ("grave", '`'), ("braceleft", '{'), ("bar", '|'),
        ("braceright", '}'), ("asciitilde", '~'), ("quoteleft", '‘'), ("quoteright", '’'), ("quotedblleft", '“'), ("quotedblright", '”'),
        ("quotesinglbase", '‚'), ("quotedblbase", '„'), ("endash", '–'), ("emdash", '—'), ("bullet", '•'), ("ellipsis", '…'),
        ("degree", '°'), ("section", '§'), ("paragraph", '¶'), ("copyright", '©'), ("registered", '®'), ("trademark", '™'), ("Euro", '€'),
        ("sterling", '£'), ("yen", '¥'), ("cent", '¢'), ("currency", '¤'), ("guillemotleft", '«'), ("guillemotright", '»'),
        ("guilsinglleft", '‹'), ("guilsinglright", '›'), ("periodcentered", '·'), ("middot", '·'), ("ordfeminine", 'ª'),
        ("ordmasculine", 'º'), ("plusminus", '±'), ("multiply", '×'), ("divide", '÷'), ("onehalf", '½'), ("onequarter", '¼'),
        ("threequarters", '¾'), ("exclamdown", '¡'), ("questiondown", '¿'), ("fraction", '/'), ("dagger", '†'), ("daggerdbl", '‡'),
        ("perthousand", '‰'), ("mu", 'µ'), ("acute", '´'), ("dieresis", '¨'), ("cedilla", '¸'), ("macron", '¯'), ("circumflex", 'ˆ'),
        ("tilde", '˜'), ("brokenbar", '¦'), ("logicalnot", '¬'), ("florin", 'ƒ'),
        // Türkçe
        ("Ccedilla", 'Ç'), ("ccedilla", 'ç'), ("Gbreve", 'Ğ'), ("gbreve", 'ğ'), ("Idotaccent", 'İ'), ("Idot", 'İ'), ("dotlessi", 'ı'),
        ("Odieresis", 'Ö'), ("odieresis", 'ö'), ("Scedilla", 'Ş'), ("scedilla", 'ş'), ("Scommaaccent", 'Ş'), ("scommaaccent", 'ş'),
        ("Udieresis", 'Ü'), ("udieresis", 'ü'), ("Acircumflex", 'Â'), ("acircumflex", 'â'), ("Icircumflex", 'Î'), ("icircumflex", 'î'),
        ("Ucircumflex", 'Û'), ("ucircumflex", 'û'),
        // Latin-1'in kalanı (yabancı ad ve unvanlar)
        ("Agrave", 'À'), ("Aacute", 'Á'), ("Atilde", 'Ã'), ("Adieresis", 'Ä'), ("Aring", 'Å'), ("AE", 'Æ'), ("Egrave", 'È'), ("Eacute", 'É'),
        ("Ecircumflex", 'Ê'), ("Edieresis", 'Ë'), ("Igrave", 'Ì'), ("Iacute", 'Í'), ("Idieresis", 'Ï'), ("Eth", 'Ð'), ("Ntilde", 'Ñ'),
        ("Ograve", 'Ò'), ("Oacute", 'Ó'), ("Ocircumflex", 'Ô'), ("Otilde", 'Õ'), ("Oslash", 'Ø'), ("Ugrave", 'Ù'), ("Uacute", 'Ú'),
        ("Yacute", 'Ý'), ("Thorn", 'Þ'), ("germandbls", 'ß'), ("agrave", 'à'), ("aacute", 'á'), ("atilde", 'ã'), ("adieresis", 'ä'),
        ("aring", 'å'), ("ae", 'æ'), ("egrave", 'è'), ("eacute", 'é'), ("ecircumflex", 'ê'), ("edieresis", 'ë'), ("igrave", 'ì'),
        ("iacute", 'í'), ("idieresis", 'ï'), ("eth", 'ð'), ("ntilde", 'ñ'), ("ograve", 'ò'), ("oacute", 'ó'), ("ocircumflex", 'ô'),
        ("otilde", 'õ'), ("oslash", 'ø'), ("ugrave", 'ù'), ("uacute", 'ú'), ("yacute", 'ý'), ("thorn", 'þ'), ("ydieresis", 'ÿ'),
        ("OE", 'Œ'), ("oe", 'œ'), ("Scaron", 'Š'), ("scaron", 'š'), ("Zcaron", 'Ž'), ("zcaron", 'ž'), ("Ydieresis", 'Ÿ'),
    ];
    let mut harfler = ad.chars();
    if let (Some(tek), None) = (harfler.next(), harfler.next()) {
        return tek.is_ascii_alphanumeric().then(|| tek.to_string());
    }
    if let Some((_, h)) = TABLO.iter().find(|(a, _)| *a == ad) {
        return Some(h.to_string());
    }
    // Bitişik harfler
    match ad {
        "fi" => return Some("fi".into()),
        "fl" => return Some("fl".into()),
        "ff" => return Some("ff".into()),
        "ffi" => return Some("ffi".into()),
        "ffl" => return Some("ffl".into()),
        _ => {}
    }
    let onaltili = |s: &str| u32::from_str_radix(s, 16).ok().and_then(char::from_u32).map(|c| c.to_string());
    if let Some(k) = ad.strip_prefix("uni").filter(|k| k.len() >= 4 && k.len() % 4 == 0) {
        let s: String = k.as_bytes().chunks(4).filter_map(|p| onaltili(std::str::from_utf8(p).ok()?)).collect();
        return (!s.is_empty()).then_some(s);
    }
    if let Some(k) = ad.strip_prefix('u').filter(|k| (4..=6).contains(&k.len()) && k.chars().all(|c| c.is_ascii_hexdigit())) {
        return onaltili(k);
    }
    // "a.sc", "Scedilla.alt" gibi türevler: noktadan önceki ad
    ad.split_once('.').filter(|(bas, _)| !bas.is_empty()).and_then(|(bas, _)| glif(bas))
}

fn tr_ascii_kucuk(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// UTF-16BE baytları → metin.
fn utf16be(b: &[u8]) -> String {
    let birimler: Vec<u16> = b.chunks(2).map(|p| if p.len() == 2 { u16::from_be_bytes([p[0], p[1]]) } else { p[0] as u16 }).collect();
    String::from_utf16_lossy(&birimler)
}

fn kod_degeri(b: &[u8]) -> u32 {
    b.iter().fold(0u32, |a, c| (a << 8) | *c as u32)
}

/// `/ToUnicode` CMap'i: (kod uzunluğu bayt olarak, kod → metin).
fn cmap_oku(metin: &[u8]) -> (Option<usize>, HashMap<u32, String>) {
    let mut o = Oku { b: metin, i: 0 };
    let (mut harita, mut uzunluk) = (HashMap::new(), None);
    let mut kip = "";
    let mut bekleyen: Vec<N> = Vec::new();
    while let Some(n) = o.nesne(0) {
        match n {
            N::Islec(op) => {
                match op.as_str() {
                    "begincodespacerange" => kip = "alan",
                    "beginbfchar" => kip = "harf",
                    "beginbfrange" => kip = "aralik",
                    "endcodespacerange" | "endbfchar" | "endbfrange" => kip = "",
                    _ => {}
                }
                bekleyen.clear();
            }
            x if !kip.is_empty() => {
                bekleyen.push(x);
                match kip {
                    "alan" if bekleyen.len() == 2 => {
                        if let N::Dize(a) = &bekleyen[0] {
                            uzunluk.get_or_insert(a.len().max(1));
                        }
                        bekleyen.clear();
                    }
                    "harf" if bekleyen.len() == 2 => {
                        if let (N::Dize(k), N::Dize(h)) = (&bekleyen[0], &bekleyen[1]) {
                            harita.insert(kod_degeri(k), utf16be(h));
                        }
                        bekleyen.clear();
                    }
                    "aralik" if bekleyen.len() == 3 => {
                        if let (N::Dize(a), N::Dize(b)) = (&bekleyen[0], &bekleyen[1]) {
                            let (alt, ust) = (kod_degeri(a), kod_degeri(b));
                            if ust >= alt && ust - alt <= 0xFFFF && harita.len() <= ESLEME_SINIRI {
                                match &bekleyen[2] {
                                    N::Dize(h) => {
                                        let mut birimler: Vec<u16> = h.chunks(2).map(|p| if p.len() == 2 { u16::from_be_bytes([p[0], p[1]]) } else { p[0] as u16 }).collect();
                                        if !birimler.is_empty() {
                                            let son = *birimler.last().unwrap();
                                            for kod in alt..=ust {
                                                *birimler.last_mut().unwrap() = son.wrapping_add((kod - alt) as u16);
                                                harita.insert(kod, String::from_utf16_lossy(&birimler));
                                            }
                                        }
                                    }
                                    N::Dizi(d) => {
                                        for (i, x) in d.iter().enumerate() {
                                            if let N::Dize(h) = x {
                                                harita.insert(alt.wrapping_add(i as u32), utf16be(h));
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        bekleyen.clear();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    (uzunluk, harita)
}

impl Belge<'_> {
    fn yazi_kur(&self, f: &BTreeMap<String, N>) -> Yazi {
        let type0 = f.get("Subtype").map(|x| self.coz(x)).and_then(ad_degeri) == Some("Type0");
        let mut y = Yazi { cift: type0, varsayilan: if type0 { 1000.0 } else { 500.0 }, ..Default::default() };
        if let Some(tu) = f.get("ToUnicode") {
            if let Some(ic) = self.akis_coz(tu) {
                let (uzunluk, harita) = cmap_oku(&ic);
                if !harita.is_empty() {
                    y.harita = harita;
                    // Kod uzunluğu yalnız bileşik (Type0) yazı tipinde eşlemeden alınır: basit yazı tipinin kodu hep tek
                    // bayttır; bazı üreticiler ona da <0000> <FFFF> kod alanı yazar (dizgi ikişer bayt bölünür, metin kaybolurdu).
                    if let Some(u) = uzunluk.filter(|_| type0) {
                        y.cift = u >= 2;
                    }
                }
            }
        }
        if !type0 {
            // Basit yazı tipi: taban kodlama + /Differences (ToUnicode'da olmayan kodlar için de yedek).
            // Taban: adıyla yazılmışsa o; yazılmamışsa Type1'de standart kodlama, ötekilerde (TrueType) WinAnsi.
            let ad_taban = |a: &str| match a {
                "WinAnsiEncoding" => Some(Taban::WinAnsi),
                "MacRomanEncoding" => Some(Taban::MacRoman),
                "StandardEncoding" => Some(Taban::Standart),
                _ => None,
            };
            let tur = f.get("Subtype").map(|x| self.coz(x)).and_then(ad_degeri).unwrap_or("");
            let varsayilan = if matches!(tur, "Type1" | "MMType1") { Taban::Standart } else { Taban::WinAnsi };
            let kodlama = f.get("Encoding").map(|x| self.coz(x));
            let taban = match kodlama {
                Some(N::Ad(a)) => ad_taban(a).unwrap_or(varsayilan),
                Some(N::Sozluk(k)) => k.get("BaseEncoding").map(|x| self.coz(x)).and_then(ad_degeri).and_then(ad_taban).unwrap_or(varsayilan),
                _ => varsayilan,
            };
            // Simge yazı tipleri (Symbol, ZapfDingbats, Wingdings …): kodlaması yazılmamışsa harf değildir; harf
            // sayılırsa metne anlamsız harfler karışır.
            let temel = tr_ascii_kucuk(f.get("BaseFont").map(|x| self.coz(x)).and_then(ad_degeri).unwrap_or(""));
            let simge = kodlama.is_none() && ["symbol", "dingbat", "wingding", "webding"].iter().any(|s| temel.contains(s));
            let mut basit = if simge { HashMap::new() } else { taban_tablosu(taban) };
            if let Some(N::Sozluk(k)) = kodlama {
                if let Some(N::Dizi(d)) = k.get("Differences").map(|x| self.coz(x)) {
                    let mut kod = 0u32;
                    for x in d {
                        match self.coz(x) {
                            N::Sayi(n) => kod = *n as u32,
                            N::Ad(a) => {
                                match glif(a) {
                                    Some(h) => {
                                        basit.insert(kod, h);
                                    }
                                    None => {
                                        basit.remove(&kod);
                                    }
                                }
                                kod = kod.wrapping_add(1);
                            }
                            _ => {}
                        }
                    }
                }
            }
            for (k, v) in basit {
                y.harita.entry(k).or_insert(v);
            }
            let ilk = f.get("FirstChar").map(|x| self.coz(x)).and_then(sayi_degeri).unwrap_or(0.0) as u32;
            if let Some(N::Dizi(w)) = f.get("Widths").map(|x| self.coz(x)) {
                for (i, x) in w.iter().enumerate() {
                    if let Some(g) = sayi_degeri(self.coz(x)) {
                        y.genislik.insert(ilk.wrapping_add(i as u32), g);
                    }
                }
            }
            if let Some(eksik) = f.get("FontDescriptor").and_then(|x| self.sozluk(x)).and_then(|s| s.get("MissingWidth")).map(|x| self.coz(x)).and_then(sayi_degeri) {
                if eksik > 0.0 {
                    y.varsayilan = eksik;
                }
            }
        } else if let Some(N::Dizi(alt)) = f.get("DescendantFonts").map(|x| self.coz(x)) {
            if let Some(s) = alt.first().and_then(|x| self.sozluk(x)) {
                y.varsayilan = s.get("DW").map(|x| self.coz(x)).and_then(sayi_degeri).unwrap_or(1000.0);
                if let Some(N::Dizi(w)) = s.get("W").map(|x| self.coz(x)) {
                    // [c [w1 w2 …]  c_ilk c_son w …]
                    let mut i = 0;
                    while i < w.len() && y.genislik.len() <= ESLEME_SINIRI {
                        let Some(c1) = sayi_degeri(self.coz(&w[i])) else { break };
                        match w.get(i + 1).map(|x| self.coz(x)) {
                            Some(N::Dizi(liste)) => {
                                for (k, x) in liste.iter().enumerate() {
                                    if let Some(g) = sayi_degeri(self.coz(x)) {
                                        y.genislik.insert((c1 as u32).wrapping_add(k as u32), g);
                                    }
                                }
                                i += 2;
                            }
                            Some(N::Sayi(c2)) => {
                                if let Some(g) = w.get(i + 2).map(|x| self.coz(x)).and_then(sayi_degeri) {
                                    for kod in (c1 as u32)..=(*c2 as u32).min((c1 as u32).saturating_add(0xFFFF)) {
                                        y.genislik.insert(kod, g);
                                    }
                                }
                                i += 3;
                            }
                            _ => break,
                        }
                    }
                }
            }
        }
        y
    }
}

// ── İçerik yorumlama ─────────────────────────────────────────────────────────

type Matris = [f64; 6];
const BIRIM: Matris = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn carp(a: &Matris, b: &Matris) -> Matris {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// Çıkan metin ve son yazılan parçanın bittiği yer (aygıt uzayı): boşluk / satır kararı buna göre verilir.
#[derive(Default)]
struct Cikti {
    metin: String,
    var: bool,
    x: f64,
    y: f64,
    boy: f64,
}

impl Cikti {
    fn satir(&mut self) {
        if !self.metin.is_empty() && !self.metin.ends_with('\n') {
            self.metin.push('\n');
        }
    }

    fn bosluk(&mut self) {
        if self.metin.chars().next_back().is_some_and(|c| !c.is_whitespace()) {
            self.metin.push(' ');
        }
    }
}

struct Yorum<'b, 'a> {
    belge: &'b Belge<'a>,
    yazilar: HashMap<String, std::rc::Rc<Yazi>>,
    cikti: Cikti,
    gezilen: HashSet<u32>,
    /// Kalan işleç bütçesi ([`ISLEC_SINIRI`]).
    islec_kalan: usize,
}

/// Metin durumu: yazı boyutu (Tf), harf ve sözcük aralığı (Tc, Tw), yatay ölçek (Tz).
#[derive(Clone, Copy)]
struct Bicim {
    boyut: f64,
    harf: f64,
    sozcuk: f64,
    olcek: f64,
}

/// Bir dizgiyi gösterir: boşluk / satır kararı, kodların harfe çevrilmesi, metin konumunun ilerletilmesi.
fn goster(dize: &[u8], tm: &mut Matris, ctm: &Matris, b: Bicim, cikti: &mut Cikti, yazi: Option<&Yazi>) {
    let Some(y) = yazi else { return };
    let m = carp(tm, ctm);
    let boy = (b.boyut.abs() * (m[0] * m[0] + m[1] * m[1]).sqrt()).max(0.01);
    if cikti.var {
        let dy = (m[5] - cikti.y).abs();
        if dy > 0.5 * boy.max(cikti.boy) {
            cikti.satir();
        } else {
            // Eşik 0,15 em (MuPDF'in değeri): dipnot numarasından sonraki dar boşluk (0,17 em) da yakalanır; harf arası
            // sıkıştırma / açma (TJ kaydırmaları) bunun altında kalır.
            let ara = m[4] - cikti.x;
            if ara > 0.15 * boy || ara < -1.5 * boy {
                cikti.bosluk();
            }
        }
    }
    let kodlar: Vec<u32> = if y.cift { dize.chunks(2).map(kod_degeri).collect() } else { dize.iter().map(|c| *c as u32).collect() };
    let mut ilerleme = 0.0f64;
    for kod in kodlar {
        if let Some(s) = y.harita.get(&kod).filter(|_| cikti.metin.len() < METIN_SINIRI) {
            for c in s.chars() {
                // Denetim karakterleri ve özel alan (yazı tipine özgü) kodları metne girmez.
                if c == '\u{a0}' {
                    cikti.metin.push(' ');
                } else if !c.is_control() && !('\u{e000}'..='\u{f8ff}').contains(&c) && c != '\u{fffd}' {
                    cikti.metin.push(c);
                }
            }
        }
        let g = y.genislik.get(&kod).copied().unwrap_or(y.varsayilan);
        ilerleme += (g / 1000.0 * b.boyut + b.harf + if !y.cift && kod == 32 { b.sozcuk } else { 0.0 }) * b.olcek;
    }
    *tm = carp(&[1.0, 0.0, 0.0, 1.0, ilerleme, 0.0], tm);
    let son = carp(tm, ctm);
    (cikti.var, cikti.x, cikti.y, cikti.boy) = (true, son[4], son[5], boy);
}

fn sayilar(yigin: &[N], n: usize) -> Option<Vec<f64>> {
    if yigin.len() < n {
        return None;
    }
    yigin[yigin.len() - n..].iter().map(sayi_degeri).collect()
}

impl Yorum<'_, '_> {
    fn yazi(&mut self, kaynak: &BTreeMap<String, N>, ad: &str) -> Option<std::rc::Rc<Yazi>> {
        let tablo = self.belge.sozluk(kaynak.get("Font")?)?;
        let n = tablo.get(ad)?;
        let anahtar = match n {
            N::Atif(no) => format!("#{no}"),
            _ => format!("{:p}/{ad}", tablo),
        };
        if let Some(y) = self.yazilar.get(&anahtar) {
            return Some(y.clone());
        }
        let y = std::rc::Rc::new(self.belge.yazi_kur(self.belge.sozluk(n)?));
        self.yazilar.insert(anahtar, y.clone());
        Some(y)
    }

    fn yorumla(&mut self, icerik: &[u8], kaynak: &BTreeMap<String, N>, ctm0: Matris, derinlik: usize) {
        let mut o = Oku { b: icerik, i: 0 };
        let mut yigin: Vec<N> = Vec::new();
        // Grafik durumu yığını: `q` CTM ile birlikte yazı tipini ve metin durumunu da saklar (PDF'te ikisi de grafik
        // durumunun parçasıdır; `q … /F2 Tf … Q` sonrasında eski yazı tipine dönülür).
        type Durum = (Matris, Option<std::rc::Rc<Yazi>>, [f64; 5]);
        let (mut ctm, mut durum_yigini): (Matris, Vec<Durum>) = (ctm0, Vec::new());
        let (mut tm, mut tlm): (Matris, Matris) = (BIRIM, BIRIM);
        let mut yazi: Option<std::rc::Rc<Yazi>> = None;
        let (mut boyut, mut satir_araligi, mut harf_araligi, mut sozcuk_araligi, mut olcek) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 1.0f64);
        while let Some(n) = o.nesne(0) {
            let N::Islec(op) = n else {
                if yigin.len() < 4096 {
                    yigin.push(n);
                }
                continue;
            };
            // İşleç bütçesi (form nesneleri dahil, belge başına): bittiğinde yorumlama durur.
            if self.islec_kalan == 0 {
                return;
            }
            self.islec_kalan -= 1;
            match op.as_str() {
                "q" => {
                    if durum_yigini.len() < 256 {
                        durum_yigini.push((ctm, yazi.clone(), [boyut, satir_araligi, harf_araligi, sozcuk_araligi, olcek]));
                    }
                }
                "Q" => {
                    if let Some((m, y, [b, tl, tc, tw, tz])) = durum_yigini.pop() {
                        (ctm, yazi) = (m, y);
                        (boyut, satir_araligi, harf_araligi, sozcuk_araligi, olcek) = (b, tl, tc, tw, tz);
                    }
                }
                "cm" => {
                    if let Some(s) = sayilar(&yigin, 6) {
                        ctm = carp(&[s[0], s[1], s[2], s[3], s[4], s[5]], &ctm);
                    }
                }
                "BT" => (tm, tlm) = (BIRIM, BIRIM),
                "Tf" => {
                    if let (Some(N::Ad(ad)), Some(b)) = (yigin.len().checked_sub(2).and_then(|i| yigin.get(i)), yigin.last().and_then(sayi_degeri)) {
                        yazi = self.yazi(kaynak, ad);
                        boyut = b;
                    }
                }
                "TL" => satir_araligi = yigin.last().and_then(sayi_degeri).unwrap_or(satir_araligi),
                "Tc" => harf_araligi = yigin.last().and_then(sayi_degeri).unwrap_or(harf_araligi),
                "Tw" => sozcuk_araligi = yigin.last().and_then(sayi_degeri).unwrap_or(sozcuk_araligi),
                "Tz" => olcek = yigin.last().and_then(sayi_degeri).map_or(olcek, |x| x / 100.0),
                "Td" | "TD" => {
                    if let Some(s) = sayilar(&yigin, 2) {
                        if op == "TD" {
                            satir_araligi = -s[1];
                        }
                        tlm = carp(&[1.0, 0.0, 0.0, 1.0, s[0], s[1]], &tlm);
                        tm = tlm;
                    }
                }
                "Tm" => {
                    if let Some(s) = sayilar(&yigin, 6) {
                        tlm = [s[0], s[1], s[2], s[3], s[4], s[5]];
                        tm = tlm;
                    }
                }
                "T*" => {
                    tlm = carp(&[1.0, 0.0, 0.0, 1.0, 0.0, -satir_araligi], &tlm);
                    tm = tlm;
                }
                "Tj" => {
                    if let Some(N::Dize(d)) = yigin.last() {
                        goster(d, &mut tm, &ctm, Bicim { boyut, harf: harf_araligi, sozcuk: sozcuk_araligi, olcek }, &mut self.cikti, yazi.as_deref());
                    }
                }
                "'" | "\"" => {
                    if op == "\"" {
                        if let Some(s) = yigin.len().checked_sub(3).and_then(|i| sayilar(&yigin[i..i + 2], 2)) {
                            (sozcuk_araligi, harf_araligi) = (s[0], s[1]);
                        }
                    }
                    tlm = carp(&[1.0, 0.0, 0.0, 1.0, 0.0, -satir_araligi], &tlm);
                    tm = tlm;
                    if let Some(N::Dize(d)) = yigin.last() {
                        goster(d, &mut tm, &ctm, Bicim { boyut, harf: harf_araligi, sozcuk: sozcuk_araligi, olcek }, &mut self.cikti, yazi.as_deref());
                    }
                }
                "TJ" => {
                    if let Some(N::Dizi(parcalar)) = yigin.last() {
                        for p in parcalar {
                            match p {
                                N::Dize(d) => goster(d, &mut tm, &ctm, Bicim { boyut, harf: harf_araligi, sozcuk: sozcuk_araligi, olcek }, &mut self.cikti, yazi.as_deref()),
                                N::Sayi(kaydirma) => tm = carp(&[1.0, 0.0, 0.0, 1.0, -kaydirma / 1000.0 * boyut * olcek, 0.0], &tm),
                                _ => {}
                            }
                        }
                    }
                }
                "Do" if derinlik < 5 => {
                    if let Some(N::Ad(ad)) = yigin.last() {
                        let nesne = kaynak.get("XObject").and_then(|x| self.belge.sozluk(x)).and_then(|t| t.get(ad));
                        if let Some(n) = nesne {
                            let no = if let N::Atif(no) = n { Some(*no) } else { None };
                            let form = matches!(self.belge.coz(n), N::Akis(s, _, _) if s.get("Subtype").map(|x| self.belge.coz(x)).and_then(ad_degeri) == Some("Form"));
                            if form && no.is_none_or(|no| self.gezilen.insert(no)) {
                                if let (Some(ic), Some(s)) = (self.belge.akis_coz(n), self.belge.sozluk(n)) {
                                    let matris = match s.get("Matrix").map(|x| self.belge.coz(x)) {
                                        Some(N::Dizi(d)) if d.len() == 6 => {
                                            let v: Vec<f64> = d.iter().map(|x| sayi_degeri(self.belge.coz(x)).unwrap_or(0.0)).collect();
                                            [v[0], v[1], v[2], v[3], v[4], v[5]]
                                        }
                                        _ => BIRIM,
                                    };
                                    let ic_kaynak = s.get("Resources").and_then(|x| self.belge.sozluk(x)).unwrap_or(kaynak).clone();
                                    self.yorumla(&ic, &ic_kaynak, carp(&matris, &ctm), derinlik + 1);
                                }
                                if let Some(no) = no {
                                    self.gezilen.remove(&no);
                                }
                            }
                        }
                    }
                }
                "BI" => {
                    // Satır içi görüntü: "EI" işlecine kadar ikili veri atlanır.
                    let mut k = o.i;
                    while let Some(yer) = bul(icerik, b"EI", k) {
                        let once = yer > 0 && bosluk_mu(icerik[yer - 1]);
                        let sonra = icerik.get(yer + 2).is_none_or(|c| bosluk_mu(*c));
                        k = yer + 2;
                        if once && sonra {
                            break;
                        }
                    }
                    o.i = k;
                }
                _ => {}
            }
            yigin.clear();
        }
    }
}

impl Belge<'_> {
    /// Sayfalar, sırayla: (sayfa sözlüğü, geçerli kaynaklar).
    fn sayfalar(&self) -> Vec<(BTreeMap<String, N>, BTreeMap<String, N>)> {
        fn gez(b: &Belge, n: &N, miras: &BTreeMap<String, N>, cikti: &mut Vec<(BTreeMap<String, N>, BTreeMap<String, N>)>, gezilen: &mut HashSet<u32>, derinlik: usize) {
            if derinlik > 40 || cikti.len() > 5000 {
                return;
            }
            if let N::Atif(no) = n {
                if !gezilen.insert(*no) {
                    return;
                }
            }
            let Some(s) = b.sozluk(n) else { return };
            let kaynak = s.get("Resources").and_then(|x| b.sozluk(x)).unwrap_or(miras).clone();
            match s.get("Kids").map(|x| b.coz(x)) {
                Some(N::Dizi(cocuklar)) => {
                    for c in cocuklar {
                        gez(b, c, &kaynak, cikti, gezilen, derinlik + 1);
                    }
                }
                _ => {
                    if s.contains_key("Contents") {
                        cikti.push((s.clone(), kaynak));
                    }
                }
            }
        }
        let mut cikti = Vec::new();
        let katalog = self.nesneler.values().find(|n| matches!(n, N::Sozluk(s) if s.get("Type").and_then(ad_degeri) == Some("Catalog") && s.contains_key("Pages")));
        if let Some(N::Sozluk(k)) = katalog {
            gez(self, &k["Pages"], &BTreeMap::new(), &mut cikti, &mut HashSet::new(), 0);
        }
        if cikti.is_empty() {
            // Katalog okunamadıysa: sayfa nesneleri numara sırasıyla.
            let mut nolar: Vec<&u32> = self.nesneler.keys().collect();
            nolar.sort();
            for no in nolar {
                if let N::Sozluk(s) = &self.nesneler[no] {
                    if s.get("Type").and_then(ad_degeri) == Some("Page") && s.contains_key("Contents") {
                        let kaynak = s.get("Resources").and_then(|x| self.sozluk(x)).cloned().unwrap_or_default();
                        cikti.push((s.clone(), kaynak));
                    }
                }
            }
        }
        cikti
    }
}

/// PDF'in metni: sayfalar sırayla, sayfalar arasında boş satır. PDF değilse ya da okunabilir metin yoksa (taranmış
/// belge, eşlemesiz yazı tipi) boş döner.
pub fn metin(pdf: &[u8]) -> String {
    metin_butceli(pdf, ISLEC_SINIRI)
}

/// [`metin`], işleç bütçesi verilerek (sınamalar küçük bütçeyle dener).
fn metin_butceli(pdf: &[u8], islec_siniri: usize) -> String {
    if !pdf.starts_with(b"%PDF") && bul(&pdf[..pdf.len().min(1024)], b"%PDF", 0).is_none() {
        return String::new();
    }
    // Düğüm bütçesi bu belge için dolar (işlev bitince sınırsıza döner: başka çağrıları etkilemesin).
    struct Butce;
    impl Drop for Butce {
        fn drop(&mut self) {
            DUGUM_KALAN.with(|k| k.set(usize::MAX));
            NESNE_KALAN.with(|k| k.set(usize::MAX));
        }
    }
    DUGUM_KALAN.with(|k| k.set(DUGUM_SINIRI));
    let _butce = Butce;
    let belge = Belge::oku(pdf);
    let mut yorum = Yorum { belge: &belge, yazilar: HashMap::new(), cikti: Cikti::default(), gezilen: HashSet::new(), islec_kalan: islec_siniri };
    for (sayfa, kaynak) in belge.sayfalar() {
        let mut icerik: Vec<u8> = Vec::new();
        match sayfa.get("Contents").map(|x| belge.coz(x)) {
            Some(N::Dizi(parcalar)) => {
                for p in parcalar {
                    if let Some(ic) = belge.akis_coz(p) {
                        icerik.extend(ic);
                        icerik.push(b'\n');
                    }
                }
            }
            Some(_) => {
                if let Some(ic) = sayfa.get("Contents").and_then(|x| belge.akis_coz(x)) {
                    icerik = ic;
                }
            }
            None => {}
        }
        yorum.cikti.var = false;
        if !yorum.cikti.metin.is_empty() {
            yorum.cikti.satir();
            yorum.cikti.metin.push('\n');
        }
        yorum.yorumla(&icerik, &kaynak, BIRIM, 0);
    }
    // Düzen: satır içi boşluklar tek, satır başı / sonu boşluksuz, art arda en çok bir boş satır.
    let mut cikti = String::with_capacity(yorum.cikti.metin.len());
    let mut bos_satir = 0;
    for satir in yorum.cikti.metin.lines() {
        let s = satir.split_whitespace().collect::<Vec<_>>().join(" ");
        if s.is_empty() {
            bos_satir += 1;
            if bos_satir > 1 || cikti.is_empty() {
                continue;
            }
        } else {
            bos_satir = 0;
        }
        cikti.push_str(&s);
        cikti.push('\n');
    }
    cikti.trim_end().to_string()
}

/// İndirilmiş belgenin metni: PDF ise kendisi; zip paketi ise (e-Yazışma paketi `.eyp`: üst yazı + ekler) içindeki
/// PDF'lerin metni, paketteki sırayla. Başka biçimde (HTML kabuk, görüntü, e-posta) boş.
pub fn belge_metni(bayt: &[u8]) -> String {
    if bayt.starts_with(b"%PDF") {
        return metin(bayt);
    }
    if !bayt.starts_with(b"PK") {
        return String::new();
    }
    let Ok(mut zip) = zip::ZipArchive::new(std::io::Cursor::new(bayt)) else { return String::new() };
    let mut parcalar: Vec<String> = Vec::new();
    for i in 0..zip.len().min(50) {
        let Ok(mut f) = zip.by_index(i) else { continue };
        // Paket bombasına karşı: yalnız PDF adlı, 40 MB'tan küçük girişler.
        if !f.name().to_lowercase().ends_with(".pdf") || f.size() > 40 * 1024 * 1024 {
            continue;
        }
        let mut ic = Vec::new();
        if (&mut f).take(40 * 1024 * 1024).read_to_end(&mut ic).is_ok() {
            let m = metin(&ic);
            if !m.is_empty() {
                parcalar.push(m);
            }
        }
    }
    parcalar.join("\n\n")
}

/// Belgenin metni, okunabiliyorsa bu modülle; okunamıyorsa (boş çıkarsa) kaba okuyucuyla (`pdf_govde_metni`).
pub fn metin_ya_da_kaba(pdf: &[u8]) -> String {
    let m = metin(pdf);
    if m.chars().filter(|c| c.is_alphanumeric()).count() >= 20 {
        m
    } else {
        crate::icra_tebligat::pdf_govde_metni(pdf)
    }
}

/// Sınamalar için: satırları Helvetica ile yazan tek sayfalık en küçük PDF (yalnız ASCII; parantez ve ters eğik çizgi
/// içermeyen metin).
#[cfg(test)]
pub(crate) fn deneme_pdf(satirlar: &[&str]) -> Vec<u8> {
    let mut icerik = String::from("BT /F1 10 Tf 14 TL 50 780 Td ");
    for s in satirlar {
        icerik.push_str(&format!("({s}) Tj T* "));
    }
    icerik.push_str("ET");
    let mut b = b"%PDF-1.4\n".to_vec();
    for (no, govde) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        (3, "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"),
    ] {
        b.extend(format!("{no} 0 obj\n{govde}\nendobj\n").as_bytes());
    }
    b.extend(format!("4 0 obj\n<< /Length {} >>\nstream\n{icerik}\nendstream\nendobj\n%%EOF\n", icerik.len()).as_bytes());
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En küçük PDF: nesneler elle yazılır (çapraz başvuru tablosu gerekmez). `akis`: (sözlük eki, içerik).
    fn pdf(nesneler: &[(u32, String)], akislar: &[(u32, &str, Vec<u8>)]) -> Vec<u8> {
        let mut b = b"%PDF-1.5\n".to_vec();
        for (no, govde) in nesneler {
            b.extend(format!("{no} 0 obj\n{govde}\nendobj\n").as_bytes());
        }
        for (no, ek, icerik) in akislar {
            b.extend(format!("{no} 0 obj\n<< /Length {} {ek} >>\nstream\n", icerik.len()).as_bytes());
            b.extend(icerik);
            b.extend(b"\nendstream\nendobj\n");
        }
        b.extend(b"%%EOF\n");
        b
    }

    fn sikistir(veri: &[u8]) -> Vec<u8> {
        use std::io::Write as _;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(veri).unwrap();
        z.finish().unwrap()
    }

    const KATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
    const AGAC: &str = "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>";
    const SAYFA: &str = "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>";

    #[test]
    fn sayilar_ve_sozdizimi() {
        assert_eq!((sayi_coz(b"12"), sayi_coz(b"-3.5"), sayi_coz(b"+.5"), sayi_coz(b"4.")), (Some(12.0), Some(-3.5), Some(0.5), Some(4.0)));
        assert_eq!((sayi_coz(b"-"), sayi_coz(b"1.2.3"), sayi_coz(b"Tj")), (None, None, None));
        let mut o = Oku { b: b"<< /A 1 0 R /B [ (a\\(b\\)\\051) <4142> /C#20D ] /E null >> 7 Tj", i: 0 };
        let N::Sozluk(s) = o.nesne(0).unwrap() else { panic!() };
        assert_eq!(s["A"], N::Atif(1));
        assert_eq!(s["B"], N::Dizi(vec![N::Dize(b"a(b))".to_vec()), N::Dize(b"AB".to_vec()), N::Ad("C D".into())]));
        assert_eq!((o.nesne(0), o.nesne(0), o.nesne(0)), (Some(N::Sayi(7.0)), Some(N::Islec("Tj".into())), None));
        // "1 0 0 1 …" içerik akışında başvuru sanılmaz; "RG" işleci "R" değildir.
        let mut o = Oku { b: b"1 0 0 RG 5 0 R", i: 0 };
        let okunan: Vec<N> = std::iter::from_fn(|| o.nesne(0)).collect();
        assert_eq!(okunan, vec![N::Sayi(1.0), N::Sayi(0.0), N::Sayi(0.0), N::Islec("RG".into()), N::Atif(5)]);
    }

    /// Basit yazı tipi: WinAnsi + /Differences ile Türkçe harfler denetim kodlarında (SGK raporundaki gibi); konuma
    /// göre boşluk ve satır.
    #[test]
    fn farklar_tablosu_ve_konum() {
        let yazi1 = "<< /Type /Font /Subtype /TrueType /BaseFont /A /FirstChar 32 /Widths [250] /Encoding /WinAnsiEncoding >>";
        let yazi2 = "<< /Type /Font /Subtype /TrueType /BaseFont /B /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [ 1 /gbreve /Idot /dotlessi /scedilla 16 /Scedilla ] >> >>";
        let icerik = b"q 1 0 0 1 0 0 cm BT /F2 10 Tf 1 0 0 1 100 700 Tm (\\2c) Tj 1 0 0 1 110 700 Tm (ra) Tj 1 0 0 1 124 700 Tm (Dairesi) Tj ET Q
BT /F2 10 Tf 1 0 0 1 100 680 Tm (Yukar\\3daki Bilgiler Do\\1rultusunca) Tj 1 0 0 1 290 680 Tm (Haciz Eklenmi\\4tir.) Tj ET
BT /F1 10 Tf 100 660 Td [(Bor) -20 (\\347) 10 (lu) -600 (Ad\\375)] TJ 0 -14 Td (\\020ube) Tj ET"
            .to_vec();
        let b = pdf(&[(1, KATALOG.into()), (2, AGAC.into()), (3, SAYFA.into()), (5, yazi1.into()), (6, yazi2.into())], &[(4, "", icerik)]);
        // "İc" + "ra" bitişik konumlarda → boşluksuz; "Dairesi" aralıklı → boşluk; aynı satırdaki iki parça tek satır.
        // F1'de 0xFD WinAnsi'de "ý"dir (Türkçe "ı" değil): eşleme yazı tipinin dediği gibidir. 0x10 F1'de tanımsız → atlanır.
        assert_eq!(metin(&b), "İcra Dairesi\nYukarıdaki Bilgiler Doğrultusunca Haciz Eklenmiştir.\nBorçlu Adý\nube");
    }

    /// İki baytlı kodlar + /ToUnicode (bfchar, bfrange dizgili ve dizili); sıkıştırılmış içerik; TJ kaydırmasıyla boşluk.
    #[test]
    fn tounicode_ve_iki_bayt() {
        let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap
1 begincodespacerange <0000> <FFFF> endcodespacerange
3 beginbfchar <0003> <0020> <0010> <0130> <0011> <00660069> endbfchar
2 beginbfrange <0020> <0022> <0061> <0030> <0031> [<015F> <011F>] endbfrange
endcmap"
            .to_vec();
        let yazi = "<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H /DescendantFonts [8 0 R] /ToUnicode 7 0 R >>";
        let alt = "<< /Type /Font /Subtype /CIDFontType2 /DW 500 /W [ 3 [250] 16 17 600 ] >>";
        // "İ" "a" "b" "c" + (büyük kaydırma) + "ş" "ğ" "fi"; ikinci satırda kodu eşlenmemiş glif (0x0099) yazılmaz.
        let icerik = sikistir(b"BT /F1 12 Tf 50 500 Td [<0010002000210022> -900 <003000310011>] TJ 0 -20 Td <00200099> Tj ET");
        let agac = "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /Font << /F1 5 0 R >> >> >>";
        let b = pdf(&[(1, KATALOG.into()), (2, agac.into()), (3, SAYFA.into()), (5, yazi.into()), (8, alt.into())],
                    &[(4, "/Filter /FlateDecode", icerik), (7, "", cmap)]);
        assert_eq!(metin(&b), "İabc şğfi\na");
    }

    /// Nesneler sıkıştırılmış nesne akışında (/ObjStm): katalog, sayfa ağacı, sayfa ve yazı tipi oradan okunur.
    /// Form nesnesi (Do) içindeki metin de alınır.
    #[test]
    fn nesne_akisi_ve_form() {
        let govdeler = [
            KATALOG.to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /Contents [4 0 R] /Resources << /Font << /F1 5 0 R >> /XObject << /Fm1 9 0 R >> >> >>".to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        let nolar = [1u32, 2, 3, 5];
        let (mut dizin, mut veri) = (String::new(), String::new());
        for (no, g) in nolar.iter().zip(&govdeler) {
            dizin.push_str(&format!("{no} {} ", veri.len()));
            veri.push_str(g);
            veri.push(' ');
        }
        let ham = format!("{dizin}{veri}");
        let akis = sikistir(ham.as_bytes());
        let ek = format!("/Type /ObjStm /N 4 /First {} /Filter /FlateDecode", dizin.len());
        let form = b"BT /F1 9 Tf 0 0 Td (Hesap bulunmamaktadir.) Tj ET".to_vec();
        let b = pdf(&[], &[(10, &ek, akis), (4, "", b"BT /F1 9 Tf 72 700 Td (Sayin) Tj ET q 1 0 0 1 72 650 cm /Fm1 Do Q".to_vec()),
                           (9, "/Type /XObject /Subtype /Form /BBox [0 0 100 100]", form)]);
        assert_eq!(metin(&b), "Sayin\nHesap bulunmamaktadir.");
        // PDF olmayan veri ve metinsiz PDF: boş.
        assert_eq!(metin(b"PK\x03\x04"), "");
        assert_eq!(metin(&pdf(&[(1, KATALOG.into()), (2, AGAC.into())], &[])), "");
    }

    /// Taban kodlamalar: kodlaması yazılmamış Type1 → standart kodlama ("ı" 0xF5, kesme 0xA9; bir banka cevabındaki
    /// gibi); MacRoman adıyla; /Differences tabanı yazılmamış Type1'de yine standart; kodlamasız simge yazı tipi okunmaz.
    #[test]
    fn taban_kodlamalar() {
        let agac = "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /Font << /F1 5 0 R /F2 6 0 R /F3 7 0 R /F4 8 0 R >> >> >>";
        let f1 = "<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+Helvetica >>";
        let f2 = "<< /Type /Font /Subtype /TrueType /BaseFont /Arial /Encoding /MacRomanEncoding >>";
        let f3 = "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding << /Type /Encoding /Differences [ 65 /Scedilla ] >> >>";
        let f4 = "<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>";
        let icerik = b"BT /F1 10 Tf 50 700 Td (Yaz\\365 \\251a\\251) Tj 0 -14 Td /F2 10 Tf (\\215\\237) Tj 0 -14 Td /F3 10 Tf (A\\365k) Tj 0 -14 Td /F4 10 Tf (abc) Tj ET".to_vec();
        let b = pdf(&[(1, KATALOG.into()), (2, agac.into()), (3, SAYFA.into()), (5, f1.into()), (6, f2.into()), (7, f3.into()), (8, f4.into())], &[(4, "", icerik)]);
        assert_eq!(metin(&b), "Yazı 'a'\nçü\nŞık");
        assert_eq!((taban_tablosu(Taban::WinAnsi)[&0xF5].as_str(), taban_tablosu(Taban::Standart)[&0xF5].as_str(), taban_tablosu(Taban::MacRoman)[&0xF5].as_str()), ("õ", "ı", "ı"));
    }

    /// Bozuk belge çökertmez ve belleği tüketmez: kesik dosya, bozulmuş baytlar, derin iç içe nesne, kapanmayan dizgi,
    /// akla yatkın olmayan sözlük değerleri (öngörücü genişliği, kod numaraları).
    #[test]
    fn bozuk_belgeler() {
        let saglam = deneme_pdf(&["Sayin Mudurluk,", "Hak ve alacagi yoktur."]);
        for kes in (0..saglam.len()).step_by(13) {
            let _ = metin(&saglam[..kes]);
        }
        for i in (0..saglam.len()).step_by(5) {
            let mut b = saglam.clone();
            b[i] = b[i].wrapping_add(97);
            let _ = metin(&b);
            b[i] = b'[';
            let _ = metin(&b);
            b[i] = b'(';
            let _ = metin(&b);
        }
        let derin = format!("%PDF-1.4\n1 0 obj\n{}{}\nendobj\n", "[".repeat(5000), "<<".repeat(5000));
        assert_eq!(metin(derin.as_bytes()), "");
        assert_eq!(metin(b"%PDF-1.4\n1 0 obj\n(kapanmayan"), "");
        let ic = sikistir(b"1 0 2 0 << /Type /Catalog >>");
        let b = pdf(&[], &[(9, "/Type /ObjStm /N 99999999999 /First 4 /Filter /FlateDecode /DecodeParms << /Predictor 12 /Columns 99999999999 /Colors 99999999 >>", ic)]);
        assert_eq!(metin(&b), "");
        let yazi = "<< /Type /Font /Subtype /Type0 /DescendantFonts [<< /DW 500 /W [4294967295 4294967295 600 4294967290 [1 2 3 4 5 6 7 8 9 10]] >>] >>";
        let f2 = "<< /Type /Font /Subtype /TrueType /FirstChar 4294967295 /Widths [1 2 3] /Encoding << /Differences [4294967295 /a /b /c] >> >>";
        let agac = "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>";
        let b = pdf(&[(1, KATALOG.into()), (2, agac.into()), (3, SAYFA.into()), (5, yazi.into()), (6, f2.into())], &[(4, "", b"BT /F1 10 Tf <0041> Tj /F2 10 Tf (abc) Tj ET".to_vec())]);
        let _ = metin(&b);
        // İç içe form nesneleriyle çoğaltılan içerik (her düzeyde 300 çağrı, beş düzey): işleç bütçesi keser, asılı kalmaz.
        let cagri = "/Fm Do ".repeat(300);
        let form = |no: u32| (no, format!("/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << /XObject << /Fm {} 0 R >> /Font << /F1 5 0 R >> >>", no + 1), format!("BT /F1 9 Tf (a) Tj ET {cagri}").into_bytes());
        let sayfa = "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /XObject << /Fm 10 0 R >> >> >>";
        let yazi1 = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
        let formlar: Vec<(u32, String, Vec<u8>)> = (10..16).map(form).collect();
        let mut akislar: Vec<(u32, &str, Vec<u8>)> = vec![(4, "", cagri.clone().into_bytes())];
        akislar.extend(formlar.iter().map(|(no, ek, ic)| (*no, ek.as_str(), ic.clone())));
        let b = pdf(&[(1, KATALOG.into()), (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into()), (3, sayfa.into()), (5, yazi1.into())], &akislar);
        // Küçük bütçeyle denenir (tam bütçe aynı yoldan geçer; sınama hızlı kalsın): 300^5 çağrı yerine en çok 50.000 işleç.
        let bas = std::time::Instant::now();
        let m = metin_butceli(&b, 50_000);
        let harf = m.chars().filter(|c| *c == 'a').count();
        assert!(harf > 100 && harf <= 50_000 && bas.elapsed().as_secs() < 10, "{harf} harf, {:?}", bas.elapsed());
        // Dev dizi (tek nesnede milyonlarca sayı): nesne bütçesi keser; sonraki belge bundan etkilenmez.
        let dev = format!("%PDF-1.4\n1 0 obj\n[{}]\nendobj\n", "1 ".repeat(1_000_000));
        assert_eq!(metin(dev.as_bytes()), "");
        assert_eq!(metin(&saglam), "Sayin Mudurluk,\nHak ve alacagi yoktur.");
        // Sayfa ağacında döngü (çocuk kendini gösterir): sonsuz gezinme olmaz.
        let b = pdf(&[(1, KATALOG.into()), (2, "<< /Type /Pages /Kids [2 0 R 2 0 R] >>".into())], &[]);
        assert_eq!(metin(&b), "");
    }

    /// Belge metni: PDF'in kendisi; paketin (.eyp) içindeki PDF'ler sırayla; başka biçimde boş.
    #[test]
    fn belge_metni_paket() {
        use std::io::Write as _;
        let ust = deneme_pdf(&["Sayin Mudurluk,", "Ilgi yaziniz incelendi."]);
        let ek = deneme_pdf(&["Borclunun hak ve alacagi yoktur."]);
        assert_eq!(belge_metni(&ust), "Sayin Mudurluk,\nIlgi yaziniz incelendi.");
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (ad, veri) in [("ust_yazi.pdf", &ust[..]), ("paket.xml", &b"<x/>"[..]), ("Ekler/EK1.PDF", &ek[..])] {
            z.start_file(ad, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(veri).unwrap();
        }
        let paket = z.finish().unwrap().into_inner();
        assert_eq!(belge_metni(&paket), "Sayin Mudurluk,\nIlgi yaziniz incelendi.\n\nBorclunun hak ve alacagi yoktur.");
        assert_eq!((belge_metni(b"<html>ileti ektedir</html>"), belge_metni(b"PK bozuk")), (String::new(), String::new()));
        // Yazı tipi çözülemeyen PDF'te kaba okuyucuya düşülür; çözülende bu modülün metni kullanılır.
        assert_eq!(metin_ya_da_kaba(&ust), "Sayin Mudurluk,\nIlgi yaziniz incelendi.");
    }

    /// `q` / `Q` yazı tipini de saklar; basit yazı tipinde iki baytlık kod alanı yazan eşleme metni kaybettirmez.
    #[test]
    fn grafik_durumu_ve_tek_bayt() {
        let cmap = b"1 begincodespacerange <0000> <FFFF> endcodespacerange\n2 beginbfchar <0041> <015E> <0042> <0131> endbfchar".to_vec();
        let agac = "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>";
        let f1 = "<< /Type /Font /Subtype /TrueType /BaseFont /A /Encoding /WinAnsiEncoding /ToUnicode 7 0 R >>";
        let f2 = "<< /Type /Font /Subtype /TrueType /BaseFont /B /Encoding << /Type /Encoding /Differences [ 65 /X /Y ] >> >>";
        // F1: "A" → Ş, "B" → ı (tek baytlık kodlar; kod alanı iki bayt yazılmış). q içinde F2'ye geçilir, Q'dan sonra F1.
        let icerik = b"BT /F1 10 Tf 50 700 Td (AB) Tj ET q BT /F2 10 Tf 50 680 Td (AB) Tj ET Q BT 50 660 Td (BA) Tj ET".to_vec();
        let b = pdf(&[(1, KATALOG.into()), (2, agac.into()), (3, SAYFA.into()), (5, f1.into()), (6, f2.into())], &[(4, "", icerik), (7, "", cmap)]);
        assert_eq!(metin(&b), "Şı\nXY\nıŞ");
    }

    #[test]
    fn glif_adlari() {
        assert_eq!((glif("A").as_deref(), glif("Idot").as_deref(), glif("dotlessi").as_deref(), glif("uni0131").as_deref()), (Some("A"), Some("İ"), Some("ı"), Some("ı")));
        assert_eq!((glif("u015F").as_deref(), glif("scedilla.alt").as_deref(), glif("fi").as_deref(), glif("g123")), (Some("ş"), Some("ş"), Some("fi"), None));
    }

    /// Gerçek PDF'lerle elle sınama (belgeler depoya girmez). Her PDF için yalnız sayılar yazdırılır; istenirse metin
    /// depo DIŞI bir klasöre yazılır (kişisel veri içerir).
    /// `CU_ORNEK_PDF=<klasör> [CU_METIN_KLASOR=<klasör>] cargo test --lib pdf_metin::tests::gercek_pdfler -- --ignored --nocapture`
    ///
    /// `CU_REFERANS_KLASOR=<klasör>` verilirse her PDF, adı en uzun ortak önekli `.txt` dosyasıyla (başka bir araçla
    /// çıkarılmış metin) karşılaştırılır: sözcük örtüşmesi (%) ve `banka_cevabi::coz` sonucunun aynı olup olmadığı.
    #[test]
    #[ignore]
    fn gercek_pdfler() {
        let klasor = std::env::var("CU_ORNEK_PDF").expect("CU_ORNEK_PDF verilmeli");
        let referanslar: Vec<(String, String)> = std::env::var("CU_REFERANS_KLASOR")
            .ok()
            .and_then(|k| std::fs::read_dir(k).ok())
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .filter(|e| e.path().extension().is_some_and(|u| u == "txt"))
                    .filter_map(|e| Some((e.path().file_stem()?.to_string_lossy().to_string(), std::fs::read_to_string(e.path()).ok()?)))
                    .collect()
            })
            .unwrap_or_default();
        let sozcukler = |s: &str| -> Vec<String> {
            crate::icra_tebligat::tr_kucuk(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
        };
        let (mut karsilastirilan, mut ayni_sonuc) = (0, 0);
        let mut yollar: Vec<_> = std::fs::read_dir(&klasor).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
        yollar.sort();
        for (sira, p) in yollar.iter().enumerate() {
            let Ok(bayt) = std::fs::read(p) else { continue };
            if !bayt.starts_with(b"%PDF") && !bayt.starts_with(b"PK") {
                continue;
            }
            let bas = std::time::Instant::now();
            // Paket (.eyp) ise içindeki PDF'lerin metni.
            let m = belge_metni(&bayt);
            let sure = bas.elapsed().as_millis();
            let harf = m.chars().filter(|c| c.is_alphabetic()).count();
            let turkce = m.chars().filter(|c| "çğıöşüÇĞİÖŞÜ".contains(*c)).count();
            let sozcuk = m.split_whitespace().count();
            let c = crate::banka_cevabi::coz(&m);
            let ad = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let mut ek = String::new();
            let ortak = |a: &str, b: &str| a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
            if let Some((_, rm)) = referanslar.iter().filter(|(stem, _)| ortak(stem, &ad) >= 6).max_by_key(|(stem, _)| ortak(stem, &ad)) {
                let rc = crate::banka_cevabi::coz(rm);
                let (benim, onun) = (sozcukler(&m), sozcukler(rm));
                let mut sayac: HashMap<&str, i32> = HashMap::new();
                for w in &benim {
                    *sayac.entry(w.as_str()).or_default() += 1;
                }
                let mut bulunan = 0;
                for w in &onun {
                    if let Some(n) = sayac.get_mut(w.as_str()).filter(|n| **n > 0) {
                        *n -= 1;
                        bulunan += 1;
                    }
                }
                let oran = if onun.is_empty() { 0 } else { bulunan * 100 / onun.len() };
                karsilastirilan += 1;
                if rc == c {
                    ayni_sonuc += 1;
                }
                ek = format!(" | başvuru: sözcüklerin %{oran}'i bende var ({} / {}), sonuç {}{}", bulunan, onun.len(),
                             if rc == c { "AYNI" } else { "FARKLI" },
                             if rc == c { String::new() } else { format!(" (başvuru: {} / {} tutar / önceki haciz {}; bende önceki haciz {}; dayanak aynı: {})", rc.sonuc, rc.tutarlar.len(), rc.onceki_haciz, c.onceki_haciz, rc.dayanak == c.dayanak) });
            }
            println!("{:>2}. {:>8} B | {:>5} ms | {:>6} harf, {:>4} Türkçe harf, {:>5} sözcük, {:>4} satır | banka cevabı: {} ({} tutar){ek}",
                     sira + 1, bayt.len(), sure, harf, turkce, sozcuk, m.lines().count(), c.sonuc, c.tutarlar.len());
            if let Ok(k) = std::env::var("CU_METIN_KLASOR") {
                let _ = std::fs::write(std::path::Path::new(&k).join(format!("{ad}.txt")), &m);
            }
        }
        if karsilastirilan > 0 {
            println!("Başvuruyla karşılaştırılan: {karsilastirilan}; banka cevabı sonucu aynı: {ayni_sonuc}");
        }
    }
}
