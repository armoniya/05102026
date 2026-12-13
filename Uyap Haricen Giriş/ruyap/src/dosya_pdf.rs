//! Dosya penceresinden PDF (30.11.2026; kullanıcı isteği: "Nedir" ve "Ne oldu" sekmeleri ayrı ya da birleşik PDF).
//!
//! Tarayıcı, pencerede görünen içeriği sade bir belge modeline çevirir (düğmeler, formlar, süzgeçler atılır; bütün
//! bölümler açık; tablo süzgeci uygulanmaz) ve `POST /__cu__/veri/dosya_pdf` ile gönderir. Burada model UDF içeriğine
//! (content.xml) çevrilir ve Armonia Yazı'nın da kullandığı `udf_pdf::udf_pdf_uret` ile PDF yapılır. UYAP'a istek gitmez,
//! bir şey kaydedilmez. Günlük iş raporunun PDF'i de (`gunluk_rapor.rs`) bu modelle yazılır.
//!
//! Model: `{ust?, baslik, alt, dosya_adi, sayfa_alti, bloklar: [{t: "h1"|"h2"|"h3", m}, {t: "p", m, k?: küçük, l?: bağlantı},
//! {t: "kv", s: [[ad, değer]]}, {t: "tablo", b: [başlıklar], s: [[hücreler]], o?: oranlar, boyut?},
//! {t: "kartlar", s: [[sayı, ad]]}]}`. Hücre: dizgi ya da `{m, l?: bağlantı, r?: "RRGGBB" yazı rengi, k?: kalın}`.
//! Yedi ya da daha çok sütunlu tablo varsa sayfa yatay olur.
//!
//! Görünüm (12.12.2026, kullanıcı: "daha şık"; renk kararı: Armonia adaçayı): başlık üstünde küçük üst yazı, altında
//! adaçayı çizgi; h1 altında ince çizgi; tablolar ızgarasız, başlık satırı açık adaçayı zeminli ve her sayfada yinelenir,
//! satırlar bir açık bir beyaz, aralarında ince gri çizgi. Bunlar `udf_pdf`'in yalnız bizim belgelerimizin kullandığı
//! `cu…` öznitelikleridir; UYAP evrakının çizimi değişmez.

use serde_json::Value;
use std::io::{Cursor, Write};

const AILE: &str = "Arial";
const SINIR_BLOK: usize = 6000;
const SINIR_HUCRE: usize = 3000;
const SINIR_METIN: usize = 3_000_000;

/// UDF `foreground` değeri (ARGB, işaretli).
const fn renk(rgb: u32) -> i32 {
    (0xFF00_0000 | rgb) as i32
}
// Armonia paleti (DESIGN.md: adaçayı #7D9A7D, koyu #1F2A24); basımda gri tonlara iner, okunur kalır.
const KOYU: i32 = renk(0x1F2A24);
const GRI: i32 = renk(0x5B655E);
const SOLUK: i32 = renk(0x7A847D);
const ADACAYI_KOYU: i32 = renk(0x4A6B4C);
const BAG: i32 = renk(0x2F6B4F);
const C_ADACAYI: &str = "7D9A7D";
const C_BASLIK_ZEMIN: &str = "E4ECE2";
const C_ZEBRA: &str = "F5F8F3";
const C_CIZGI: &str = "DCE3D9";
const C_KART: &str = "EEF3EC";

struct Yazici {
    metin: String,
    uzunluk: usize, // karakter (udf_pdf karakter sırasıyla dilimler)
    xml: String,
}

#[derive(Clone, Copy)]
struct Kosu {
    boyut: f64,
    kalin: bool,
    renk: Option<i32>,
}

/// Tablo hücresi: metin, isteğe bağlı bağlantı, yazı rengi ve kalınlık.
#[derive(Clone, Default)]
struct Hucre {
    m: String,
    l: Option<String>,
    r: Option<i32>,
    k: bool,
}

fn temiz(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .map(|c| if c == '\t' { ' ' } else { c })
        .collect::<String>()
        .replace("]]>", "]] >")
}

fn kirp(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

impl Yazici {
    fn yeni() -> Self {
        Yazici { metin: String::new(), uzunluk: 0, xml: String::new() }
    }

    /// Paragraf: metin satır sonlarında ayrı paragraflara bölünür. Döner: paragraf(lar)ın XML'i.
    fn paragraf(&mut self, metin: &str, k: Kosu, ust: f64, alt: f64) -> String {
        self.paragraf_bagli(metin, k, ust, alt, None)
    }

    /// Bağlantılı paragraf (`link`: http(s) adresi; PDF'te tıklanır, koyu yeşil ve altı çizili yazılır).
    fn paragraf_bagli(&mut self, metin: &str, k: Kosu, ust: f64, alt: f64, link: Option<&str>) -> String {
        let link = link.map(str::trim).filter(|l| l.starts_with("http://") || l.starts_with("https://"));
        let k = if link.is_some() { Kosu { renk: Some(BAG), ..k } } else { k };
        let baglanti = link.map(|l| format!(" link=\"{}\" underline=\"true\"", xml_kac(l))).unwrap_or_default();
        let mut out = String::new();
        let satirlar: Vec<String> = temiz(metin).split('\n').map(|x| x.trim_end().to_string()).collect();
        let n = satirlar.len();
        for (i, satir) in satirlar.into_iter().enumerate() {
            let govde = if satir.is_empty() { " ".to_string() } else { satir };
            let parca = format!("{govde}\n");
            let uz = parca.chars().count();
            let bas = self.uzunluk;
            self.metin.push_str(&parca);
            self.uzunluk += uz;
            let renk = k.renk.map(|r| format!(" foreground=\"{r}\"")).unwrap_or_default();
            let su = if i == 0 { ust } else { 0.0 };
            let sa = if i + 1 == n { alt } else { 0.0 };
            out.push_str(&format!(
                "<paragraph Alignment=\"0\" SpaceAbove=\"{su}\" SpaceBelow=\"{sa}\"><content startOffset=\"{bas}\" length=\"{uz}\" family=\"{AILE}\" size=\"{}\" bold=\"{}\"{renk}{baglanti} /></paragraph>",
                k.boyut, k.kalin
            ));
        }
        out
    }

    /// Yatay çizgi (başlık ve h1 altında): yüksekliği sıfır, tek hücreli tablo.
    fn cizgi(&mut self, renk: &str, kalin: f64, ust: f64, alt: f64) -> String {
        format!(
            "<table columnCount=\"1\" columnSpans=\"1.0\" border=\"borderNone\" cuPad=\"0,0\" SpaceAbove=\"{ust}\" SpaceBelow=\"{alt}\"><row rowType=\"dataRow\" height=\"0\" cuAlt=\"{renk}:{kalin}\"><cell></cell></row></table>"
        )
    }

    /// Liste tablosu: zeminli başlık satırı (her sayfada yinelenir), açık / beyaz satırlar, aralarında ince çizgi.
    fn tablo(&mut self, basliklar: &[String], satirlar: &[Vec<Hucre>], boyut: f64, oranlar: &[f64]) -> String {
        let spans = oranlar.iter().map(|x| format!("{x:.1}")).collect::<Vec<_>>().join(",");
        let tekrar = if basliklar.is_empty() { "" } else { " cuBaslikTekrar=\"true\"" };
        let mut out = format!(
            "<table columnCount=\"{}\" columnSpans=\"{spans}\" border=\"borderNone\" cuPad=\"4,2.6\" cuCizgi=\"{C_CIZGI}:0.4\"{tekrar} SpaceAbove=\"3\" SpaceBelow=\"10\">",
            oranlar.len()
        );
        if !basliklar.is_empty() {
            out.push_str(&format!("<row rowType=\"dataRow\" cuBaslik=\"true\" cuZemin=\"{C_BASLIK_ZEMIN}\" cuAlt=\"{C_ADACAYI}:0.9\">"));
            for i in 0..oranlar.len() {
                let h = basliklar.get(i).map(String::as_str).unwrap_or("");
                out.push_str("<cell>");
                out.push_str(&self.paragraf(&kirp(h, 200), Kosu { boyut: (boyut - 0.3).max(6.0), kalin: true, renk: Some(KOYU) }, 0.0, 0.0));
                out.push_str("</cell>");
            }
            out.push_str("</row>");
        }
        for (si, s) in satirlar.iter().enumerate() {
            let zemin = if si % 2 == 1 { format!(" cuZemin=\"{C_ZEBRA}\"") } else { String::new() };
            out.push_str(&format!("<row rowType=\"dataRow\"{zemin}>"));
            for i in 0..oranlar.len() {
                let h = s.get(i).cloned().unwrap_or_default();
                out.push_str("<cell>");
                out.push_str(&self.paragraf_bagli(&kirp(&h.m, SINIR_HUCRE), Kosu { boyut, kalin: h.k, renk: Some(h.r.unwrap_or(KOYU)) }, 0.0, 0.0, h.l.as_deref()));
                out.push_str("</cell>");
            }
            out.push_str("</row>");
        }
        out.push_str("</table>");
        out
    }

    /// Ad: değer satırları: ızgarasız iki sütun; ad gri ve küçük, değer koyu; aralarında ince çizgi.
    fn kv(&mut self, satirlar: &[Vec<Hucre>]) -> String {
        let mut out = format!("<table columnCount=\"2\" columnSpans=\"1.0,2.6\" border=\"borderNone\" cuPad=\"4,2.4\" cuCizgi=\"{C_CIZGI}:0.4\" SpaceAbove=\"2\" SpaceBelow=\"9\">");
        for s in satirlar {
            let ad = s.first().cloned().unwrap_or_default();
            let deger = s.get(1).cloned().unwrap_or_default();
            out.push_str("<row rowType=\"dataRow\"><cell>");
            out.push_str(&self.paragraf(&kirp(&ad.m, 300), Kosu { boyut: 8.0, kalin: false, renk: Some(GRI) }, 0.0, 0.0));
            out.push_str("</cell><cell>");
            out.push_str(&self.paragraf_bagli(&kirp(&deger.m, SINIR_HUCRE), Kosu { boyut: 8.6, kalin: deger.k, renk: Some(deger.r.unwrap_or(KOYU)) }, 0.0, 0.0, deger.l.as_deref()));
            out.push_str("</cell></row>");
        }
        out.push_str("</table>");
        out
    }

    /// Sayı kartları (günlük raporun özeti): satır başına en çok beş kart, aralarında boşluk.
    fn kartlar(&mut self, kartlar: &[(String, String)]) -> String {
        const SATIR: usize = 5;
        let mut out = String::new();
        let parca: Vec<&[(String, String)]> = kartlar.chunks(SATIR).collect();
        let son = parca.len();
        for (pi, p) in parca.into_iter().enumerate() {
            let spans = (0..SATIR).map(|i| if i == 0 { "10.0" } else { "0.8,10.0" }).collect::<Vec<_>>().join(",");
            out.push_str(&format!(
                "<table columnCount=\"{}\" columnSpans=\"{spans}\" border=\"borderNone\" cuPad=\"7,4.5\" SpaceAbove=\"{}\" SpaceBelow=\"{}\"><row rowType=\"dataRow\">",
                SATIR * 2 - 1,
                if pi == 0 { 4 } else { 0 },
                if pi + 1 == son { 10 } else { 4 }
            ));
            for i in 0..SATIR {
                if i > 0 {
                    out.push_str("<cell></cell>");
                }
                match p.get(i) {
                    Some((sayi, ad)) => {
                        out.push_str(&format!("<cell cuZemin=\"{C_KART}\">"));
                        out.push_str(&self.paragraf(&kirp(sayi, 20), Kosu { boyut: 15.0, kalin: true, renk: Some(KOYU) }, 0.0, 0.0));
                        out.push_str(&self.paragraf(&kirp(ad, 60), Kosu { boyut: 7.4, kalin: false, renk: Some(GRI) }, 0.5, 0.0));
                        out.push_str("</cell>");
                    }
                    None => out.push_str("<cell></cell>"),
                }
            }
            out.push_str("</row></table>");
        }
        out
    }
}

/// Hücre metni: dizgi ya da `{"m": metin, ...}`.
fn metin_al(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Object(o) if o.contains_key("m") => metin_al(&o["m"]),
        x => x.to_string(),
    }
}

/// `RRGGBB` (başında # olabilir) → UDF rengi.
fn renk_coz(s: &str) -> Option<i32> {
    let h = s.trim().trim_start_matches('#');
    (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(renk)
}

fn hucre(v: &Value) -> Hucre {
    Hucre {
        m: metin_al(v),
        l: v["l"].as_str().map(str::to_string),
        r: v["r"].as_str().and_then(renk_coz),
        k: v["k"].as_bool().unwrap_or(false),
    }
}

fn dizi(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(metin_al).collect()).unwrap_or_default()
}

fn hucreler(v: &Value) -> Vec<Hucre> {
    v.as_array().map(|a| a.iter().map(hucre).collect()).unwrap_or_default()
}

/// Sütun oranları: en uzun hücre sözcüğü ve ortalama uzunluk birlikte (4–40 arası); dar sütun ezilmesin.
fn oranlar(basliklar: &[String], satirlar: &[Vec<String>], n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let mut en = 0usize;
            let mut top = 0usize;
            let mut say = 0usize;
            for s in std::iter::once(basliklar.to_vec()).chain(satirlar.iter().cloned()) {
                if let Some(h) = s.get(i) {
                    let uz = h.chars().count().min(200);
                    en = en.max(h.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0));
                    top += uz;
                    say += 1;
                }
            }
            let ort = if say > 0 { top as f64 / say as f64 } else { 4.0 };
            (ort.max(en as f64 * 0.8)).clamp(4.0, 40.0)
        })
        .collect()
}

/// Modelden UDF içeriği (content.xml). Ayrı tutuldu: testler XML'i de denetler.
pub fn udf_icerigi(model: &Value) -> Result<(String, bool), String> {
    let bloklar = model["bloklar"].as_array().ok_or("Belge boş.")?;
    if bloklar.is_empty() {
        return Err("Belge boş.".into());
    }
    if bloklar.len() > SINIR_BLOK {
        return Err("Belge çok uzun.".into());
    }
    let yatay = bloklar.iter().any(|b| b["t"] == "tablo" && b["b"].as_array().map_or(0, |a| a.len()).max(
        b["s"].as_array().and_then(|s| s.iter().map(|r| r.as_array().map_or(0, |x| x.len())).max()).unwrap_or(0)) >= 7);
    let mut y = Yazici::yeni();
    let mut govde = String::new();
    // Üst yazı (küçük, adaçayı): belgenin türü; yoksa programın adı.
    let ust = metin_al(&model["ust"]);
    let ust = if ust.trim().is_empty() { "Çoklu UYAP".to_string() } else { ust };
    govde.push_str(&y.paragraf(&kirp(&ust, 120), Kosu { boyut: 7.5, kalin: true, renk: Some(ADACAYI_KOYU) }, 0.0, 1.5));
    let baslik = metin_al(&model["baslik"]);
    if !baslik.trim().is_empty() {
        govde.push_str(&y.paragraf(&baslik, Kosu { boyut: 16.0, kalin: true, renk: Some(KOYU) }, 0.0, 2.0));
    }
    let alt = metin_al(&model["alt"]);
    if !alt.trim().is_empty() {
        govde.push_str(&y.paragraf(&alt, Kosu { boyut: 8.3, kalin: false, renk: Some(GRI) }, 0.0, 0.0));
    }
    govde.push_str(&y.cizgi(C_ADACAYI, 1.6, 5.0, 8.0));
    for b in bloklar {
        let t = b["t"].as_str().unwrap_or("");
        match t {
            "h1" => {
                govde.push_str(&y.paragraf(&metin_al(&b["m"]), Kosu { boyut: 12.5, kalin: true, renk: Some(KOYU) }, 14.0, 0.0));
                govde.push_str(&y.cizgi(C_ADACAYI, 0.7, 3.0, 5.0));
            }
            "h2" => govde.push_str(&y.paragraf(&metin_al(&b["m"]), Kosu { boyut: 10.0, kalin: true, renk: Some(ADACAYI_KOYU) }, 10.0, 3.0)),
            "h3" => govde.push_str(&y.paragraf(&metin_al(&b["m"]), Kosu { boyut: 9.0, kalin: true, renk: Some(KOYU) }, 6.0, 2.0)),
            "p" => {
                let kucuk = b["k"].as_bool().unwrap_or(false);
                let k = if kucuk { Kosu { boyut: 7.8, kalin: false, renk: Some(SOLUK) } } else { Kosu { boyut: 8.8, kalin: false, renk: Some(KOYU) } };
                govde.push_str(&y.paragraf_bagli(&kirp(&metin_al(&b["m"]), 20_000), k, 1.0, 3.0, b["l"].as_str()));
            }
            "kv" => {
                let satirlar: Vec<Vec<Hucre>> = b["s"].as_array().map(|a| a.iter().map(hucreler).collect()).unwrap_or_default();
                if !satirlar.is_empty() {
                    govde.push_str(&y.kv(&satirlar));
                }
            }
            "kartlar" => {
                let k: Vec<(String, String)> = b["s"]
                    .as_array()
                    .map(|a| a.iter().map(|x| (metin_al(&x[0]), metin_al(&x[1]))).collect())
                    .unwrap_or_default();
                if !k.is_empty() {
                    govde.push_str(&y.kartlar(&k));
                }
            }
            "tablo" => {
                let basliklar = dizi(&b["b"]);
                let satirlar: Vec<Vec<Hucre>> = b["s"].as_array().map(|a| a.iter().map(hucreler).collect()).unwrap_or_default();
                let n = basliklar.len().max(satirlar.iter().map(Vec::len).max().unwrap_or(0));
                if n == 0 {
                    continue;
                }
                // Sütun oranları modelde verilebilir ("o"; günlük iş raporu: metin sütunları geniş).
                let verilen: Vec<f64> = b["o"].as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| *x > 0.0).collect()).unwrap_or_default();
                let o = if verilen.len() == n {
                    verilen
                } else {
                    let metinler: Vec<Vec<String>> = satirlar.iter().map(|s| s.iter().map(|h| h.m.clone()).collect()).collect();
                    oranlar(&basliklar, &metinler, n)
                };
                let boyut = b["boyut"].as_f64().filter(|x| (6.0..=11.0).contains(x)).unwrap_or(if n >= 9 { 7.0 } else { 7.6 });
                govde.push_str(&y.tablo(&basliklar, &satirlar, boyut, &o));
            }
            _ => {}
        }
        if y.uzunluk > SINIR_METIN {
            return Err("Belge çok uzun.".into());
        }
    }
    let dosya_no = kirp(&temiz(&metin_al(&model["sayfa_alti"])).replace('\n', " "), 120);
    let on_ek = xml_kac(&if dosya_no.is_empty() { "Çoklu UYAP · Sayfa".to_string() } else { format!("Çoklu UYAP · {dosya_no} · Sayfa") });
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<template format_id=\"1.8\" >\n<content><![CDATA[{}]]></content>\
         <properties><pageFormat mediaSizeName=\"1\" leftMargin=\"40.0\" rightMargin=\"40.0\" topMargin=\"38.0\" bottomMargin=\"44.0\" \
         paperOrientation=\"{}\" headerFOffset=\"20.0\" footerFOffset=\"22.0\" /></properties>\n<elements resolver=\"hvl-default\" >\n\
         <footer background=\"-1\" foreground=\"-16777216\" pageNumber-spec=\"BOTTOM_RIGHT_2112\" pageNumber-foreStr=\"{on_ek}\" \
         pageNumber-fontFace=\"{AILE}\" pageNumber-fontSize=\"7.2\" pageNumber-color=\"{SOLUK}\" pageNumber-seperator=\" / \"></footer>\n{govde}\n</elements>\n</template>",
        y.metin,
        if yatay { "0" } else { "1" }
    );
    Ok((xml, yatay))
}


fn xml_kac(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn uret(model: &Value) -> Result<Vec<u8>, String> {
    let (xml, _) = udf_icerigi(model)?;
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("content.xml", zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
    z.write_all(xml.as_bytes()).map_err(|e| e.to_string())?;
    let udf = z.finish().map_err(|e| e.to_string())?.into_inner();
    crate::udf_pdf::udf_pdf_uret(&udf)
}

/// İndirilecek dosyanın adı: yasak karakterler atılır.
pub fn dosya_adi(model: &Value) -> String {
    let ham = metin_al(&model["dosya_adi"]);
    let ad: String = ham
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(120)
        .collect();
    let ad = if ad.is_empty() { "Dosya".to_string() } else { ad };
    if ad.to_lowercase().ends_with(".pdf") { ad } else { format!("{ad}.pdf") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(sutun: usize) -> Value {
        let b: Vec<String> = (0..sutun).map(|i| format!("Sütun {i}")).collect();
        json!({"baslik": "2024/2210 · Manisa 2. İcra Dairesi", "alt": "Nedir ve Ne oldu · 30.11.2026 16:30", "sayfa_alti": "2024/2210",
               "dosya_adi": "2024/2210 Nedir: Ne oldu?", "bloklar": [
            {"t": "h1", "m": "Nedir"}, {"t": "h2", "m": "Dosya bilgileri"},
            {"t": "kv", "s": [["Takip türü", "İlamsız Takip"], ["Alacak", "12.500,50 TL"]]},
            {"t": "p", "m": "Not: <özel> & \"tırnak\" ]]> çok\nsatırlı", "k": true},
            {"t": "tablo", "b": b, "s": [vec!["ÇĞİÖŞÜ çğıöşü"; sutun], vec!["x"; sutun - 1]]}]})
    }

    #[test]
    fn udf_ve_pdf() {
        let (xml, yatay) = udf_icerigi(&model(4)).unwrap();
        assert!(!yatay);
        assert!(xml.contains("paperOrientation=\"1\""));
        assert!(xml.contains("]] >") && !xml.contains("]]> çok"), "CDATA kapanışı kaçırılır");
        assert!(xml.contains("Takip türü\n") && xml.contains("satırlı\n"));
        roxmltree::Document::parse(&xml).expect("geçerli XML");
        let (_, yatay) = udf_icerigi(&model(8)).unwrap();
        assert!(yatay, "yedi ve üstü sütun yatay sayfa");
        let pdf = uret(&model(8)).unwrap();
        assert!(pdf.starts_with(b"%PDF"), "PDF üretilir");
        assert!(udf_icerigi(&json!({"bloklar": []})).is_err());
        assert_eq!(dosya_adi(&model(3)), "2024-2210 Nedir- Ne oldu-.pdf");
        assert_eq!(dosya_adi(&json!({})), "Dosya.pdf");
    }

    /// Elle: tarayıcı sınamasının yakaladığı modelden PDF (`CU_PDF_MODEL=model.json CU_PDF_CIKTI=cikti.pdf`).
    #[test]
    #[ignore]
    fn ornek_modelden_pdf() {
        let (Ok(g), Ok(c)) = (std::env::var("CU_PDF_MODEL"), std::env::var("CU_PDF_CIKTI")) else { return };
        let model: Value = serde_json::from_str(&std::fs::read_to_string(g).unwrap()).unwrap();
        std::fs::write(c, uret(&model).unwrap()).unwrap();
    }

    #[test]
    fn oran_dar_sutunu_ezmez() {
        let o = oranlar(&["No".into(), "Açıklama".into()], &[vec!["1".into(), "çok uzun bir açıklama metni ".repeat(5)]], 2);
        assert!(o[0] >= 4.0 && o[1] <= 40.0 && o[1] > o[0], "{o:?}");
    }
}
