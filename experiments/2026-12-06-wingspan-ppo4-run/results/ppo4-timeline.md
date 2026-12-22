# ppo4: bird ranking as training goes

Each row ranks one window of training games alone. Spearman = rank agreement (1 = same order); (n) = top-20 overlap.

| iterations | games | ± (median 95%) | eval pts | vs previous | vs pilot-c2c-g25 | vs ppo1-2p | vs bmb-2p | vs old:v2-core-c2c/gen0025 | keep vs value | top 5 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0–100 | 40130 | 0.33 | 8.61 |  | 0.79 (14) |  |  | 0.59 (6) | 0.60 | Eastern Kingbird, Spotted Towhee, Belted Kingfisher, Barn Swallow, Black-Billed Magpie |
| 100–200 | 39901 | 0.32 | 12.4 | 0.77 (19) | 0.66 (15) |  |  | 0.50 (6) | 0.72 | Killdeer, Belted Kingfisher, Franklin's Gull, Eastern Kingbird, Spotted Towhee |
| 200–300 | 40007 | 0.32 | 16.92 | 0.81 (19) | 0.62 (14) | 0.61 (10) |  | 0.43 (6) | 0.78 | Franklin's Gull, Killdeer, Belted Kingfisher, Spotted Towhee, Eastern Kingbird |
| 300–400 | 40031 | 0.32 | 20.84 | 0.81 (17) | 0.60 (11) | 0.68 (12) |  | 0.46 (7) | 0.76 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 400–500 | 40101 | 0.33 | 21.96 | 0.77 (19) | 0.60 (10) | 0.68 (13) | 0.57 (11) | 0.43 (7) | 0.80 | Franklin's Gull, Killdeer, Belted Kingfisher, Spotted Towhee, Eastern Kingbird |
| 500–600 | 39823 | 0.33 | 22.92 | 0.78 (19) | 0.58 (9) | 0.68 (14) | 0.56 (12) | 0.44 (7) | 0.78 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 600–700 | 40066 | 0.33 | 21.58 | 0.79 (18) | 0.55 (9) | 0.66 (16) | 0.54 (14) | 0.40 (7) | 0.75 | Franklin's Gull, Killdeer, Belted Kingfisher, Spotted Towhee, Eastern Kingbird |
| 700–800 | 39917 | 0.33 | 21.83 | 0.80 (19) | 0.56 (9) | 0.68 (16) | 0.58 (15) | 0.45 (7) | 0.77 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 800–900 | 39987 | 0.33 | 24.52 | 0.81 (19) | 0.54 (9) | 0.70 (15) | 0.57 (14) | 0.44 (6) | 0.76 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 900–1000 | 39936 | 0.33 | 24.65 | 0.77 (19) | 0.52 (9) | 0.62 (16) | 0.55 (14) | 0.41 (7) | 0.75 | Franklin's Gull, Killdeer, Belted Kingfisher, Spotted Towhee, Eastern Kingbird |
| 1000–1100 | 40080 | 0.33 | 26.28 | 0.80 (19) | 0.56 (8) | 0.69 (15) | 0.58 (13) | 0.44 (8) | 0.76 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 1100–1200 | 40070 | 0.33 | 26.1 | 0.81 (19) | 0.53 (9) | 0.65 (16) | 0.56 (14) | 0.39 (8) | 0.74 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 1200–1300 | 40095 | 0.33 | 26.77 | 0.81 (19) | 0.49 (9) | 0.63 (16) | 0.54 (14) | 0.32 (7) | 0.72 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 1300–1400 | 40016 | 0.33 | 29.54 | 0.76 (18) | 0.50 (8) | 0.70 (16) | 0.63 (15) | 0.41 (8) | 0.75 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Spotted Towhee |
| 1400–1500 | 40079 | 0.34 | 28.95 | 0.77 (19) | 0.48 (9) | 0.68 (16) | 0.60 (15) | 0.32 (7) | 0.73 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Chihuahuan Raven |
| 1500–1600 | 39963 | 0.34 | 29.65 | 0.74 (19) | 0.47 (9) | 0.69 (16) | 0.61 (14) | 0.35 (7) | 0.75 | Franklin's Gull, Killdeer, Belted Kingfisher, Eastern Kingbird, Common Raven |
| 1600–1700 | 39906 | 0.34 | 28.98 | 0.79 (19) | 0.54 (9) | 0.67 (16) | 0.61 (15) | 0.36 (7) | 0.72 | Franklin's Gull, Killdeer, Belted Kingfisher, Common Raven, Chihuahuan Raven |
| 1700–1800 | 39970 | 0.34 | 29.61 | 0.80 (20) | 0.51 (9) | 0.69 (16) | 0.58 (15) | 0.34 (7) | 0.72 | Franklin's Gull, Killdeer, Belted Kingfisher, Spotted Towhee, Common Raven |
| 1800–1900 | 39977 | 0.34 | 30.25 | 0.78 (20) | 0.43 (9) | 0.67 (16) | 0.59 (15) | 0.34 (7) | 0.77 | Franklin's Gull, Killdeer, Belted Kingfisher, Common Raven, Spotted Towhee |
| 1900–2000 | 40015 | 0.34 | 32.14 | 0.81 (19) | 0.48 (9) | 0.72 (16) | 0.57 (14) | 0.31 (8) | 0.74 | Franklin's Gull, Killdeer, Belted Kingfisher, Common Raven, Spotted Towhee |
| 2000–2100 | 40244 | 0.34 | 32.55 | 0.73 (18) | 0.40 (8) | 0.66 (17) | 0.61 (16) | 0.27 (7) | 0.76 | Franklin's Gull, Killdeer, Belted Kingfisher, Spotted Towhee, Common Raven |
| 2100–2200 | 39925 | 0.34 | 33.83 | 0.75 (18) | 0.46 (8) | 0.66 (17) | 0.58 (14) | 0.28 (6) | 0.72 | Franklin's Gull, Killdeer, Belted Kingfisher, Common Raven, Spotted Towhee |
| 2200–2300 | 39909 | 0.34 | 31.44 | 0.76 (18) | 0.50 (8) | 0.66 (17) | 0.64 (16) | 0.36 (7) | 0.75 | Franklin's Gull, Killdeer, Belted Kingfisher, Common Raven, Spotted Towhee |
| 2300–2400 | 40063 | 0.34 | 34.16 | 0.82 (18) | 0.47 (7) | 0.66 (17) | 0.62 (16) | 0.29 (6) | 0.74 | Franklin's Gull, Killdeer, Belted Kingfisher, Common Raven, Chihuahuan Raven |
