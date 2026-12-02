-- Evrak belgesi deposu (02.12.2026; kullanıcı isteği: işe tıklayınca bağlı belge açılsın, tensip programda okunsun).
-- UYAP'tan bir kez indirilen belgenin kendisi büro veritabanında durur: büronun bütün kullanıcıları için yeniden
-- istek atmadan açılır. Kalıcı anahtar birim evrak numarasıdır (UYAP'ın evrakId'si oturumluktur).
CREATE TABLE "evrak_belge" (
    "dosya_id" bigint NOT NULL REFERENCES "dosya" ("id") ON DELETE CASCADE,
    "birim_evrak_no" integer NOT NULL,
    "tur" varchar(64) NOT NULL DEFAULT '',          -- evrak türü (evrak listesinden)
    "bicim" varchar(8) NOT NULL,                    -- pdf | udf | paket | diger
    "veri" bytea NOT NULL,
    "metin" text NOT NULL DEFAULT '',               -- okunabilen metin (arama ve önizleme için)
    "alim" timestamp with time zone NOT NULL DEFAULT now(),
    "alan" varchar(120) NOT NULL DEFAULT '',
    PRIMARY KEY ("dosya_id", "birim_evrak_no")
);
