---
name: pdf-gorunumu
description: "12.12.2026: günlük rapor ve dosya penceresi (Nedir / Ne oldu) PDF'lerinin yeni görünümü, adaçayı paleti; udf_pdf'e yalnız cu… öznitelikleri eklendi; kaynakta, exe'de değil"
metadata:
  type: project
---

12.12.2026 (kullanıcı: "pdf tasarımını daha şık yap"; renk kararı: Armonia adaçayı #7D9A7D, koyu #1F2A24).
`src/dosya_pdf.rs` çizer, aşağıdaki görünüm iki belgeye de geçer:
- belgenin başında küçük üst yazı (`ust`), başlık ve altında adaçayı çizgi;
- h1'in altında ince çizgi;
- tablolar ızgarasız: başlık satırı açık adaçayı zeminli ve sayfa değişince yinelenir, satırlar bir açık bir beyaz, aralarında ince çizgi;
- kv blokları iki sütun, ad gri;
- yeni blok `kartlar` (raporun özeti);
- hücre `{m, l?, r?: "RRGGBB", k?: kalın}`;
- altlık "Çoklu UYAP · … · Sayfa".

Rapordaki durum renkleri `gunluk_rapor::durum_rengi` ile gelir.

`udf_pdf.rs` yalnız bizim belgelerimizin kullandığı özniteliklerle genişledi:
- tabloda `cuPad`, `cuCizgi`, `cuBaslikTekrar`;
- satırda `cuZemin`, `cuAlt`, `cuBaslik`;
- hücrede `cuZemin`.

Bu öznitelikleri `SatirSus` taşır. Başlık satırı sayfanın son satırı olarak kalmaz.

**Why:** Armonia Yazı ve UYAP evrakı da aynı çiziciden geçer, o yüzden onların çizimi değişmemeli: `cu…` yoksa `sus` `None` olur.

**How to apply:** Kod kaynakta; sınamalar geçti, PDF'lerin içindeki dolgu komutları sayılarak doğrulandı. PDF'leri resme çevirip görsel olarak bakmak bu makinede engellendi. Exe yenilenmedi. Örnek PDF üretmek için:
- `CU_RAPOR_PDF=x.pdf cargo test --lib rapordan_pdf`;
- `CU_PDF_MODEL=m.json CU_PDF_CIKTI=x.pdf cargo test --lib ornek_modelden_pdf -- --ignored`.

İlgili: [[gunluk-rapor-bolumleri]], [[dosya-penceresi]].
