//! UDF okuyucu (29.11.2026): UYAP belge biçiminden (zip içinde `content.xml`) belgenin metnini ve veri alanlarını çıkarır.
//!
//! `content.xml` yapısı (gerçek belgelerden; `format_id` 1.7 ve 1.8):
//!   `<template><content><![CDATA[ metin ]]></content> … <elements> … <field fieldName="dosyaNo" startOffset="42" length="7"/> …
//!   </elements> … <data><dosyaNo>2026/1</dosyaNo> …</data></template>`
//! Şablonlu belgede (talep, tensip, haciz tebliğ yazısı) CDATA yalnız şablondur: alanın yerinde alan ADI yazar; değerler
//! `<data>` içindedir. Serbest metinli belgede (`<data>` yok ya da boş) CDATA metnin kendisidir.
//!
//! Yazma tarafı (şablon doldurma) `udf_alan.rs`'tedir; bu modül yalnız okur.

use std::io::{Cursor, Read};

/// Okunmuş UDF.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Udf {
    /// Belgenin metni: şablondaki alan adlarının yerine değerleri konmuş hâli.
    pub metin: String,
    /// Veri alanları, belgedeki sırayla (aynı ad yinelenebilir: liste alanı).
    pub alanlar: Vec<(String, String)>,
}

impl Udf {
    /// Alanın ilk değeri.
    pub fn alan(&self, ad: &str) -> Option<&str> {
        self.alanlar.iter().find(|(a, _)| a == ad).map(|(_, v)| v.as_str())
    }

    /// Alanın bütün değerleri (liste alanı).
    pub fn alan_hepsi(&self, ad: &str) -> Vec<&str> {
        self.alanlar.iter().filter(|(a, _)| a == ad).map(|(_, v)| v.as_str()).collect()
    }
}

/// UDF dosyasını (zip) okur. Zip değilse ya da `content.xml` yoksa / çözülemiyorsa `None`.
pub fn oku(bayt: &[u8]) -> Option<Udf> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bayt)).ok()?;
    let mut xml = String::new();
    zip.by_name("content.xml").ok()?.read_to_string(&mut xml).ok()?;
    coz(&xml)
}

/// UDF'yi iki biçimde de okur: zip paketi (olağan) ya da düz XML (`content.xml`in kendisi; UYAP bazı evrakı böyle
/// verir: `evrak_toplu::_tur_bul` de bunu UDF sayar).
pub fn oku_her_bicim(bayt: &[u8]) -> Option<Udf> {
    oku(bayt).or_else(|| {
        let bas = String::from_utf8_lossy(&bayt[..bayt.len().min(512)]).to_lowercase();
        (bas.contains("<template") || bas.contains("<content")).then(|| coz(String::from_utf8_lossy(bayt).trim_start_matches('\u{feff}'))).flatten()
    })
}

/// `content.xml` metnini çözer.
pub fn coz(xml: &str) -> Option<Udf> {
    let secenek = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, secenek).ok()?;
    let kok = doc.root_element();
    let sablon: String = kok.children().find(|n| n.has_tag_name("content")).map(|n| n.children().filter_map(|c| c.text()).collect()).unwrap_or_default();
    // Veri alanları: <data> altındaki yaprak öğeler (gruplar düzleşir).
    let mut alanlar: Vec<(String, String)> = Vec::new();
    if let Some(data) = kok.children().find(|n| n.has_tag_name("data")) {
        for n in data.descendants().filter(|n| n.is_element() && *n != data && !n.children().any(|c| c.is_element())) {
            let deger: String = n.children().filter_map(|c| c.text()).collect();
            alanlar.push((n.tag_name().name().to_string(), deger.trim().to_string()));
        }
    }
    // Şablondaki alan aralıkları (UTF-16 birimiyle) değerleriyle değişir.
    let mut araliklar: Vec<(usize, usize, &str)> = kok
        .descendants()
        .filter(|n| n.has_tag_name("field"))
        .filter_map(|n| Some((n.attribute("startOffset")?.parse().ok()?, n.attribute("length")?.parse().ok()?, n.attribute("fieldName")?)))
        .collect();
    araliklar.sort();
    let birimler: Vec<u16> = sablon.encode_utf16().collect();
    let mut metin = String::with_capacity(sablon.len());
    let mut konum = 0usize;
    for (bas, uzunluk, ad) in araliklar {
        if bas < konum || bas + uzunluk > birimler.len() {
            continue;
        }
        let degerler: Vec<&str> = alanlar.iter().filter(|(a, _)| a == ad).map(|(_, v)| v.as_str()).collect();
        if degerler.is_empty() {
            continue;
        }
        metin.push_str(&String::from_utf16_lossy(&birimler[konum..bas]));
        metin.push_str(&degerler.join("\n"));
        konum = bas + uzunluk;
    }
    metin.push_str(&String::from_utf16_lossy(&birimler[konum..]));
    Some(Udf { metin, alanlar })
}

#[cfg(test)]
pub(crate) fn deneme_udf(xml: &str) -> Vec<u8> {
    use std::io::Write as _;
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("content.xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(xml.as_bytes()).unwrap();
    z.start_file("sign.sgn", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"imza").unwrap();
    z.finish().unwrap().into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Şablonlu belge: CDATA'da alan adı, değer `<data>` içinde; liste alanı yinelenir; grup düzleşir.
    #[test]
    fn sablonlu_belge() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<template format_id="1.7">
<content><![CDATA[T.C.
il_Ilce ilgiliIcraMudurlugu
Dosya No: dosyaNo
Borçlu: borcluBilgisi
kararAciklama
Şükrü]]></content>
<properties><pageFormat mediaSizeName="1"/></properties>
<elements>
<paragraph><content startOffset="0" length="5"/></paragraph>
<paragraph><field fieldName="il_Ilce" startOffset="5" length="7"/><content startOffset="12" length="1"/><field fieldName="ilgiliIcraMudurlugu" startOffset="13" length="19"/></paragraph>
<paragraph><content startOffset="33" length="10"/><field fieldName="dosyaNo" startOffset="43" length="7"/></paragraph>
<paragraph><field fieldName="borcluBilgisi" isList="true" startOffset="59" length="13"/></paragraph>
<paragraph><field fieldName="kararAciklama" startOffset="73" length="13"/></paragraph>
</elements>
<styles><style name="default"/></styles>
<data><il_Ilce>DENİZLİ</il_Ilce><ilgiliIcraMudurlugu>İCRA DAİRESİ</ilgiliIcraMudurlugu><dosyaNo>2026/1</dosyaNo>
<borcluBilgisiGrp><borcluBilgisi>ÖRNEK BİR</borcluBilgisi><borcluBilgisi>ÖRNEK İKİ</borcluBilgisi></borcluBilgisiGrp>
<kararAciklama><![CDATA[Dosya ve 01/02/2026 tarihli talep incelendi.]]></kararAciklama></data>
</template>"#;
        let u = coz(xml).unwrap();
        assert_eq!(u.alan("dosyaNo"), Some("2026/1"));
        assert_eq!(u.alan_hepsi("borcluBilgisi"), vec!["ÖRNEK BİR", "ÖRNEK İKİ"]);
        assert_eq!(u.alan("kararAciklama"), Some("Dosya ve 01/02/2026 tarihli talep incelendi."));
        assert_eq!(u.alan("yok"), None);
        assert_eq!(u.metin, "T.C.\nDENİZLİ İCRA DAİRESİ\nDosya No: 2026/1\nBorçlu: ÖRNEK BİR\nÖRNEK İKİ\nDosya ve 01/02/2026 tarihli talep incelendi.\nŞükrü");
        // Zip'ten okuma.
        assert_eq!(oku(&deneme_udf(xml)).unwrap().alan("il_Ilce"), Some("DENİZLİ"));
    }

    /// Serbest metinli belge: veri yok, CDATA metnin kendisi. Bozuk girdi `None`.
    #[test]
    fn serbest_metin_ve_bozuk() {
        let xml = r#"<template format_id="1.8"><content><![CDATA[Talebi ve dosya incelendi. İçerik yönünden reddi gerekmiştir.]]></content><elements><paragraph><content startOffset="0" length="10"/></paragraph></elements></template>"#;
        let u = coz(xml).unwrap();
        assert_eq!((u.metin.as_str(), u.alanlar.len()), ("Talebi ve dosya incelendi. İçerik yönünden reddi gerekmiştir.", 0));
        // Alanı olup verisi olmayan şablon: alan adı metinde kalır (değer uydurulmaz); taşan aralık yok sayılır.
        let xml = r#"<template><content><![CDATA[No: dosyaNo]]></content><elements><field fieldName="dosyaNo" startOffset="4" length="7"/><field fieldName="x" startOffset="90" length="5"/></elements><data></data></template>"#;
        assert_eq!(coz(xml).unwrap().metin, "No: dosyaNo");
        assert!(coz("<template><content>").is_none());
        assert!(oku(b"zip degil").is_none());
        assert!(oku(&{
            use std::io::Write as _;
            let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
            z.start_file("baska.xml", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"<a/>").unwrap();
            z.finish().unwrap().into_inner()
        })
        .is_none());
    }
}
