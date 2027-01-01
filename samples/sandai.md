# Sandai blend example

This simulation illustrates how rounding a blend to whole truckloads can change its moisture content. The example is for software testing only. Do not use these allocations for dispatch.

## Source and assumptions

[Ramadan, Syahrudin and Syafrianto, Universitas Tanjungpura, Table 5, page 3](https://jurnal.untan.ac.id/index.php/JMHMS/article/download/57169/75676594676#page=3) report tonnages and assays for three ROM stockpiles at PT Jaga Usaha Sandai in Ketapang. The [sample CSV](sandai.csv) uses the ROM numbers as identifiers and the reactive silica values from Table 5.

The [sample project](Sandai.blendrift) treats the reported quantities as wet tonnes, moisture as a percentage of wet mass and oxide grades as percentages of dry mass. Confirm these assumptions with the laboratory before applying the method to field data.

The paper specifies Al₂O₃ > 50%, R-SiO₂ < 5.5% and moisture < 15%. Blendrift uses inclusive limits. The example sets a minimum of 50% alumina, a maximum of 5.5% reactive silica and a maximum of 15% moisture. It leaves the Fe₂O₃ limit blank.

## Results for 2,100 wet tonnes in 70 trips

Each truck carries 30 t. The trip counts follow the order ROM 21, ROM 40 and ROM 52.

| Scenario | Trips | Al₂O₃ (%) | R-SiO₂ (%) | Fe₂O₃ (%) | Moisture (%) | Quality |
| :--- | :--- | ---: | ---: | ---: | ---: | :--- |
| Table 5 without margins | 25 / 13 / 32 | 50.00071 | 5.24525 | 8.06066 | 15.00143 | Fail |
| Table 5 with margins | 24 / 27 / 19 | 50.05036 | 5.32502 | 8.79773 | 14.94671 | Pass |
| Alternative without margins | 31 / 22 / 17 | 50.00052 | 5.29348 | 8.59282 | 14.99757 | Pass |

For the first scenario, weighted moisture is (25 × 15.26 + 13 × 14.68 + 32 × 14.93) / 70 = 15.00142857%. At two decimal places this reads as 15.00%. Blendrift displays 15.001429% and checks the full value, so the exported workbook omits the loading plan sheet.

The second scenario adds 0.05 percentage points of margin to each active limit. This raises the alumina minimum to 50.05% and lowers the reactive silica and moisture maxima to 5.45% and 14.95%. The margin is specific to this test.

## Sample identity

Tables 6 and 7 and the conclusion of the paper assign the alumina and reactive silica values differently from Table 5. To reproduce the alternative scenario, make a copy of the CSV and swap only the Al₂O₃ and R-SiO₂ values between ROM 21 and ROM 52. Leave the other columns unchanged and run the original target without margins. The change in pass status illustrates why sample identifiers must be checked against laboratory records.
