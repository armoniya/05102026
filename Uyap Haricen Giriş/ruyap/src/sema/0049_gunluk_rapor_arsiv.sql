-- Günlük iş raporu arşivi (09.12.2026, kullanıcı isteği: gün sonu arşivi). Her gün ayarlanan saatte o günün raporu
-- (bütün personel) burada saklanır; yönetici geçmiş günleri buradan açar ve PDF alır. Arşivleme UYAP'a istek atmaz:
-- yalnız o an veritabanında olan bilgi girer. Aynı gün yeniden arşivlenirse kayıt yenilenir.
CREATE TABLE gunluk_rapor_arsiv (
    gun        date        PRIMARY KEY,
    veri       jsonb       NOT NULL,
    olusturma  timestamptz NOT NULL DEFAULT now()
);
