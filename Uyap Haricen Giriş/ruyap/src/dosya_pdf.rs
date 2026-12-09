//! Dosya penceresinden PDF (30.11.2026; kullanıcı isteği: "Nedir" ve "Ne oldu" sekmeleri ayrı ya da birleşik PDF).
//!
//! Tarayıcı, pencerede görünen içeriği sade bir belge modeline çevirir (düğmeler, formlar, süzgeçler atılır; bütün
//! bölümler açık; tablo süzgeci uygulanmaz) ve `POST /__cu__/veri/dosya_pdf` ile gönderir. Burada model UDF içeriğine
//! (content.xml) çevrilir ve Armonia Yazı'nın da kullandığı `udf_pdf::udf_pdf_uret` ile PDF yapılır. UYAP'a istek gitmez,
//! bir şey kaydedilmez.
//!
//! Model: `{baslik, alt, dosya_adi, bloklar: [{t: "h1"|"h2"|"h3", m}, {t: "p", m, k?: küçük}, {t: "kv", s: [[ad, değer]]},
//! {t: "tablo", b: [başlıklar], s: [[hücreler]]}]}`. Yedi ya da daha çok sütunlu tablo varsa sayfa yatay olur.

use serde_json::Value;
use std::io::{Cursor, Write};

const AILE: &str = "Arial";
const SINIR_BLOK: usize = 6000;
const SINIR_HUCRE: usize = 3000;
const SINIR_METIN: usize = 3_000_000;
const GRI: i32 = 0xFF55_5555_u32 as i32;
const KOYU: i32 = 0xFF1F_2937_u32 as i32;
const MAVI: i32 = 0xFF1D_4ED8_u32 as i32;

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

    /// Bağlantılı paragraf (`link`: http(s) adresi; PDF'te tıklanır, mavi yazılır).
    fn paragraf_bagli(&mut self, metin: &str, k: Kosu, ust: f64, alt: f64, link: Option<&str>) -> String {
        let link = link.map(str::trim).filter(|l| l.starts_with("http://") || l.starts_with("https://"));
        let k = if link.is_some() && k.renk.is_none() { Kosu { renk: Some(MAVI), ..k } } else { k };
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

    /// Tablo. `baglar`: satır satır hücre bağlantıları (yoksa bağlantısız).
    fn tablo(&mut self, basliklar: &[String], satirlar: &[Vec<String>], boyut: f64, oranlar: &[f64], baglar: &[Vec<Option<String>>]) -> String {
        let spans = oranlar.iter().map(|x| format!("{x:.1}")).collect::<Vec<_>>().join(",");
        let mut out = format!("<table columnCount=\"{}\" columnSpans=\"{spans}\" border=\"borderCell\" SpaceAbove=\"2\" SpaceBelow=\"8\">", oranlar.len());
        let mut satir_yaz = |me: &mut Yazici, hucreler: &[String], kalin: bool, bag: Option<&Vec<Option<String>>>| {
            let mut r = String::from("<row rowType=\"dataRow\">");
            for i in 0..oranlar.len() {
                let h = hucreler.get(i).map(String::as_str).unwrap_or("");
                let l = bag.and_then(|b| b.get(i)).and_then(|x| x.as_deref());
                r.push_str("<cell>");
                r.push_str(&me.paragraf_bagli(&kirp(h, SINIR_HUCRE), Kosu { boyut, kalin, renk: None }, 0.0, 0.0, l));
                r.push_str("</cell>");
            }
            r.push_str("</row>");
            r
        };
        if !basliklar.is_empty() {
            let r = satir_yaz(self, basliklar, true, None);
            out.push_str(&r);
        }
        for (i, s) in satirlar.iter().enumerate() {
            let r = satir_yaz(self, s, false, baglar.get(i));
            out.push_str(&r);
        }
        out.push_str("</table>");
        out
    }
}

/// Hücre metni: dizgi ya da `{"m": metin, "l": bağlantı}` (bağlantılı hücre).
fn metin_al(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Object(o) if o.contains_key("m") => metin_al(&o["m"]),
        x => x.to_string(),
    }
}

fn dizi(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(metin_al).collect()).unwrap_or_default()
}

/// Satırın hücre bağlantıları (`{"m", "l"}` hücrelerinde).
fn bag_dizi(v: &Value) -> Vec<Option<String>> {
    v.as_array().map(|a| a.iter().map(|h| h["l"].as_str().map(str::to_string)).collect()).unwrap_or_default()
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
    let baslik = metin_al(&model["baslik"]);
    if !baslik.trim().is_empty() {
        govde.push_str(&y.paragraf(&baslik, Kosu { boyut: 15.0, kalin: true, renk: Some(KOYU) }, 0.0, 2.0));
    }
    let alt = metin_al(&model["alt"]);
    if !alt.trim().is_empty() {
        govde.push_str(&y.paragraf(&alt, Kosu { boyut: 8.5, kalin: false, renk: Some(GRI) }, 0.0, 8.0));
    }
    for b in bloklar {
        let t = b["t"].as_str().unwrap_or("");
        match t {
            "h1" => govde.push_str(&y.paragraf(&metin_al(&b["m"]), Kosu { boyut: 13.0, kalin: true, renk: Some(KOYU) }, 12.0, 4.0)),
            "h2" => govde.push_str(&y.paragraf(&metin_al(&b["m"]), Kosu { boyut: 11.0, kalin: true, renk: Some(KOYU) }, 9.0, 3.0)),
            "h3" => govde.push_str(&y.paragraf(&metin_al(&b["m"]), Kosu { boyut: 9.5, kalin: true, renk: None }, 5.0, 2.0)),
            "p" => {
                let kucuk = b["k"].as_bool().unwrap_or(false);
                let k = if kucuk { Kosu { boyut: 8.0, kalin: false, renk: Some(GRI) } } else { Kosu { boyut: 9.0, kalin: false, renk: None } };
                govde.push_str(&y.paragraf_bagli(&kirp(&metin_al(&b["m"]), 20_000), k, 1.0, 2.0, b["l"].as_str()));
            }
            "kv" => {
                let satirlar: Vec<Vec<String>> = b["s"].as_array().map(|a| a.iter().map(dizi).collect()).unwrap_or_default();
                if !satirlar.is_empty() {
                    let baglar: Vec<Vec<Option<String>>> = b["s"].as_array().map(|a| a.iter().map(bag_dizi).collect()).unwrap_or_default();
                    govde.push_str(&y.tablo(&[], &satirlar, 8.5, &[1.0, 2.2], &baglar));
                }
            }
            "tablo" => {
                let basliklar = dizi(&b["b"]);
                let satirlar: Vec<Vec<String>> = b["s"].as_array().map(|a| a.iter().map(dizi).collect()).unwrap_or_default();
                let n = basliklar.len().max(satirlar.iter().map(Vec::len).max().unwrap_or(0));
                if n == 0 {
                    continue;
                }
                // Sütun oranları modelde verilebilir ("o"; günlük iş raporu: metin sütunları geniş).
                let verilen: Vec<f64> = b["o"].as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| *x > 0.0).collect()).unwrap_or_default();
                let o = if verilen.len() == n { verilen } else { oranlar(&basliklar, &satirlar, n) };
                let boyut = b["boyut"].as_f64().filter(|x| (6.0..=11.0).contains(x)).unwrap_or(if n >= 9 { 7.0 } else { 7.5 });
                let baglar: Vec<Vec<Option<String>>> = b["s"].as_array().map(|a| a.iter().map(bag_dizi).collect()).unwrap_or_default();
                govde.push_str(&y.tablo(&basliklar, &satirlar, boyut, &o, &baglar));
            }
            _ => {}
        }
        if y.uzunluk > SINIR_METIN {
            return Err("Belge çok uzun.".into());
        }
    }
    let dosya_no = kirp(&temiz(&metin_al(&model["sayfa_alti"])).replace('\n', " "), 120);
    let on_ek = xml_kac(&if dosya_no.is_empty() { "Sayfa".to_string() } else { format!("{dosya_no} · Sayfa") });
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<template format_id=\"1.8\" >\n<content><![CDATA[{}]]></content>\
         <properties><pageFormat mediaSizeName=\"1\" leftMargin=\"36.0\" rightMargin=\"36.0\" topMargin=\"36.0\" bottomMargin=\"40.0\" \
         paperOrientation=\"{}\" headerFOffset=\"20.0\" footerFOffset=\"20.0\" /></properties>\n<elements resolver=\"hvl-default\" >\n\
         <footer background=\"-1\" foreground=\"-16777216\" pageNumber-spec=\"BOTTOM_RIGHT_2112\" pageNumber-foreStr=\"{on_ek}\" \
         pageNumber-fontFace=\"{AILE}\" pageNumber-fontSize=\"7.5\" pageNumber-color=\"{GRI}\" pageNumber-seperator=\" / \"></footer>\n{govde}\n</elements>\n</template>",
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
