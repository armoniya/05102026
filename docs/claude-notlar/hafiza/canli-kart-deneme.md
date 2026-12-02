---
name: canli-kart-deneme
description: "Çalışan programda gerçek UYAP dosya kartını başsız tarayıcıyla deneme (araclar/canli_kart.py); UYAP'ın yeni evrak paneli; KEP eki görüntüleme ölçümü 29.11.2026"
metadata:
  type: reference
---

Sayfa içi davranış (UYAP görüntüleyicisi, evrak ağacı, eklentilerimiz) kullanıcının tarayıcısı olmadan denenebilir: Playwright başsız Chromium + yerel jeton (`%LOCALAPPDATA%/UyapIcra/gw_local_token`, `x-uyap-local-token` başlığı yalnız 127.0.0.1:8800 isteklerine). Araç: `ruyap/araclar/canli_kart.py` (`ac` tarayıcıyı açık tutar, `adim` aynı sayfada adım betiği çalıştırır, `dur`); örnek adım `canli_kep_eki.py`. Dosya kartı `window.__uyapTazeKart` + `window.__uyapKartiAcDogrudan` ile açılır.

**Maliyet:** sayfa + kart + Evrak sekmesi ≈ 16 UYAP isteği; her belge 1 istek. 29.11 gecesi düzenek hataları yüzünden altı sayfa açılışı yaptım (≈115 istek); araç bu yüzden kalıcı yazıldı. Mesai dışında, az sayıda.

**Tuzaklar (hepsine düştüm):**
- Beklerken `time.sleep` kullanılmaz: eşzamanlı Playwright'ta `route` işleyicisi yalnız Playwright çağrısı sürerken çalışır; sleep sırasında sayfanın istekleri askıda kalır ve "belge yüklenmiyor" sanılır. `page.wait_for_timeout` kullan.
- `cdn.uyap.gov.tr` engellenmez: PDF işçisi (`pdf.worker.min.mjs`) oradan gelir; engellenince her PDF "Failed to load PDF file." der.
- `localStorage.cokluuyapBirimTuru2 = {birimId: "1101"}` önceden yazılmazsa dosya araması dokuz liste isteği atar.
- UYAP ağacında ok yok: düğüm satırına gerçek fareyle tıklanınca açılır (DevExtreme `dxclick`; `el.click()` yetmez).
- Ekran görüntüleri ve istek günlüğü kişisel veri içerir: çıktı klasörü depo dışında.

**UYAP'ın yeni evrak listesi (27.11.2026 main.js):** "Tüm Evrak" → dosya → tür klasörleri. Bir türde 25'ten fazla evrak varsa belgeler ağaç düğümü DEĞİL: tek satır "Alt Evrakları Göster (N)" → alttan açılan panel (`.ek-evrak-bottom-sheet`, 25'lik sayfalar, arama); ekler "Ekler (n)" düğmesiyle ikinci panelde. Eklentilerimizin ağaçtaki seçim kutuları ve "Evrak İndir" seçimi panel öğelerini görmez (açık konu). Görüntüleyici (`DocumentViewer`, `getUrl`) içerik türünü yanıtın Content-Type başlığından HARFİ HARFİNE alır.

**KEP eki ölçümü (26.11 exe, bir dosyada 33 banka cevabı):** `.eyp` / `.eml` eklerinin çoğu PDF olarak açılıyor (vekil çeviriyor). Açılmayanlar: TEB (pakette birden çok PDF), bir kez UYAP'tan gelen 241 baytlık `text/plain; charset=utf-8` hata metni (yinelenince PDF). Asıl sorun: satıra tıklayınca çoğu bankada yalnız "KEP İletisi: … ileti ekte yer almaktadır" kabuğu görünüyor; cevap üç tık uzakta. Kullanıcı bunu "hiçbiri açılmıyor" diye bildirdi. Düzeltme kaynakta: [[haciz-talebi-takibi]]. İlgili: [[duzeltmeyi-dogrula]], [[canli-test-sekme-grubu]].

**Ders (benim çıkarımım):** kullanıcı "çalışmıyor" dediğinde betikle uç noktayı ölçmek yetmez; onun yaptığı tıklamayı gerçek sayfada yap. Betik "çoğu açılıyor" diyordu, ekranda görünen ise kabuktu.
