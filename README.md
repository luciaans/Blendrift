<div align="center">

<img src="assets/blendrift.png" alt="Blendrift" width="128" />

# Blendrift

**Offline bauxite blending and truck allocation for Windows**

Plan a blend from stockpile assays, check grades after rounding to full truckloads,<br>
and export the loading plan to Excel.

[![Blendrift version](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fluciaans%2FBlendrift%2Fmain%2FCargo.toml&query=%24.package.version&label=Version&color=B6531B&style=for-the-badge)](Cargo.toml)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%2F%2011-162729?style=for-the-badge)](#build-on-windows)
[![Rust and egui](https://img.shields.io/badge/Rust-egui-162729?style=for-the-badge&logo=rust&logoColor=FFB374)](Cargo.toml)
[![MIT License](https://img.shields.io/badge/License-MIT-162729?style=for-the-badge)](LICENSE)

**[Download for Windows x64](https://github.com/luciaans/Blendrift/releases/download/v0.2.0/Blendrift-v0.2.0-Windows-x64.zip)** · [Release notes and SHA-256](https://github.com/luciaans/Blendrift/releases/tag/v0.2.0)

[Run the example](#plan-your-first-blend) · [Prepare lab data](#prepare-lab-data) · [Compare scenarios](#compare-two-scenarios) · [Calculation method](#calculation-method) · [Build from source](#build-on-windows)

</div>

Extract the ZIP and open `blendrift.exe`. The portable version runs without installation. Select the UK flag in the sidebar for English. The archive includes a bilingual guide and sample data.

## From stockpiles to truckloads

A blend can meet every quality limit and still fall short of the requested tonnage. In the example below, 33 truckloads meet the grade requirements but deliver 990 of the requested 1,000 tonnes. Blendrift shows both results so the planner can review the difference before dispatch.

![Blendrift loading plan showing 16 trips from Stockpile A, 17 from B and a 10 tonne shortfall](docs/screenshots/loading-plan.png)

## What changed in v0.2.0

You can now plan against a wet or dry tonnage target, set a shipping tolerance and compare material costs. Start with the example closest to your task.

| Planning question | Example | What to check |
| --- | --- | --- |
| How much can we ship at the required grade? | [Maximum.blendrift](samples/Maximum.blendrift) | [Compare the continuous maximum with full truckloads](#optimize-whole-trips) |
| Will the shipment meet a dry mass contract? | [Dry.blendrift](samples/Dry.blendrift) | [Check 849 DMT against an 850 DMT target](#check-the-shipping-tolerance) |
| How much can each stockpile supply? | [limits.csv](samples/limits.csv) | [Set minimum and maximum withdrawals](#set-stockpile-allocation-limits) |
| Which compliant blend costs the least? | [costs.csv](samples/costs.csv) | [Compare rates per wet tonne](#minimize-the-cost-of-a-fixed-blend) |

**Upgrading from v0.1.0**

Extract the new ZIP into a separate folder. Existing projects open with wet targets and the new checks disabled. Keep a copy of your original project if you still use the previous application. Projects saved with new options require a compatible version of Blendrift.

## Build on Windows

The source build targets 64-bit Windows 10 and 11. Install [Rust with rustup](https://rustup.rs/) and [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/). In the Visual Studio installer, select **Desktop development with C++** and a Windows SDK. The build uses the SDK resource compiler, `rc.exe`, to embed the application icon.

Open PowerShell and run the following commands.

```powershell
git clone https://github.com/luciaans/Blendrift.git
cd Blendrift
cargo build --release --locked
.\target\release\blendrift.exe
```

Cargo downloads dependencies on the first build. Once built, Blendrift runs offline. The interface starts in Indonesian. Select the UK flag at the bottom of the sidebar for English. The adjacent button switches between light and dark themes.

## Plan your first blend

1. Open **Data**, select **Import file**, and choose [samples/stockpile.csv](samples/stockpile.csv). Check that both stockpiles appear and that the total wet stock is 2,000 t.
2. Select **Set target**. Enter `1000` for wet tonnage, `30` for truck capacity, `47` for minimum Al₂O₃ and `6` for maximum R-SiO₂. Leave the remaining limits and margins blank.
3. Select **Calculate blend**. On the **Results** page, switch between **Optimization** and **Loading plan** to see how full trips affect the blend.
4. Check the tonnage difference and each grade. Select **Export Excel** to save the report under a new filename.

| Measure | Optimization | Loading plan |
| :--- | ---: | ---: |
| Stockpile A | 470.59 t | 480.00 t (16 trips) |
| Stockpile B | 529.41 t | 510.00 t (17 trips) |
| Total wet mass | 1,000.00 t | 990.00 t |
| Total dry mass | 847.06 t | 840.00 t |
| Al₂O₃ | 47.00% | 47.09% |
| R-SiO₂ | 5.50% | 5.46% |
| Fe₂O₃ | 11.00% | 10.97% |
| Moisture | 15.29% | 15.15% |

Truck capacity is optional. Leave it blank to calculate a continuous blend only. If you edit stock or targets after a calculation, run the calculation again before exporting.

## Choose a wet or dry target

Select **WMT** for wet metric tonnes or **DMT** for dry metric tonnes. Both modes use wet tonnes for stock, allocation limits and truck payloads. Each stockpile contributes its own dry mass. A 30 WMT load at 10% moisture supplies 27 DMT, while the same truck at 20% moisture supplies 24 DMT.

Open [Dry.blendrift](samples/Dry.blendrift) and calculate the 850 DMT target. Ordinary rounding uses the wet mass of the continuous blend to estimate the number of trips and delivers 840 DMT. **Optimize whole trips** minimizes the absolute dry mass difference and delivers 849 DMT. Check the signed difference before loading. A passing grade does not guarantee the requested tonnage.

Maximum mode maximizes mass on the selected basis. Switching units keeps each input separate. Older projects default to WMT. Dry targets use project format version 3.

### Check the shipping tolerance

For a fixed WMT or DMT target, enter a **Tonnage tolerance (±%)** and a truck capacity. Enter `0.5` to allow half a percent on either side. A 10,000 WMT target then accepts 9,950 through 10,050 WMT, including both endpoints. Enter `0` for an exact match or leave the field blank to skip the tonnage check.

Blendrift checks the unrounded tonnage after trip allocation. The tolerance does not change the optimization target or relax stock and grade limits. For example, 33 loads of 30 WMT deliver 990 WMT against a 1,000 WMT target. The plan fails at ±0.5% and passes at ±1% if grades also pass. The Excel summary retains failed results for review. The loading plan sheet appears only when all enabled checks pass.

Projects with a saved tolerance use format version 4. Older projects open with the tolerance field blank.

### Minimize the cost of a fixed blend

Enter a nonnegative `cost_per_wmt` for each stockpile in CSV, Excel or the stockpile editor. Use one currency throughout. Rates apply to wet tonnes even when the target is dry. An explicit zero means free material. A blank rate prevents cost optimization and leaves totals unavailable. Projects containing rates or the cost option use format version 5.

Select **Minimize cost** on the Target screen. Blendrift minimizes the sum of each stockpile's wet tonnes multiplied by its rate, subject to the existing grade, stock and allocation limits. With **Optimize whole trips**, a WMT target keeps the nearest truck count. A DMT target first minimizes the dry tonnage difference, then minimizes cost among equally close plans. Each integer solve has a two-second limit. Standard rounding only reports the cost of the rounded loads.

Try [costs.csv](samples/costs.csv) with a target of 1,000 WMT, 30 WMT trucks, minimum Al₂O₃ of 47% and maximum R-SiO₂ of 6%. Enable both options. The sample rates are illustrative.

| Allocation | A at 10 per WMT | B at 20 per WMT | Total cost |
| --- | ---: | ---: | ---: |
| Continuous | 700 WMT | 300 WMT | 13,000 |
| 33 full loads | 690 WMT | 300 WMT | 12,900 |

The truck plan delivers 990 WMT. Compare costs at equal tonnage or use cost per WMT or DMT to account for the difference. A shipping tolerance of ±0.5% rejects this plan even though it meets the grade limits.

## Find the maximum wet tonnage

Open [Maximum.blendrift](samples/Maximum.blendrift), select **Target**, and choose **Calculate maximum**. For your own data, select **Maximum tonnage** and enter the grade limits and margins. Blendrift maximizes wet mass across the available stock before rounding to truckloads.

With a 48% alumina minimum, the example can use 1,000 t of A and 562.5 t of B. That leaves 437.5 t of B in stock. At 30 t per truck, the rounded allocation of 33 trips from A and 19 from B yields 47.97% alumina. This loading plan fails even though the continuous blend meets the limit. The maximum applies to continuous allocations only.

### Optimize whole trips

On **Target**, enter the truck capacity and select **Optimize whole trips**. In maximum mode, Blendrift searches for the greatest feasible mass in the selected unit using full loads. The example above gives 33 trips from A and 18 from B. This delivers 1,530 t and meets the 48% alumina minimum.

For a fixed WMT target, the solver keeps the nearest whole trip count and minimizes excess alumina unless you select **Minimize cost**. It reports an error if that count cannot meet the stock and quality limits. The integer solver has a two-second time limit. A timeout leaves feasibility unresolved. Clear the checkbox to use the original rounding method.

## Prepare lab data

Select **Get template** on the Data page or copy the sample below. Use a comma-separated UTF-8 CSV file or the first worksheet of an Excel `.xlsx` workbook. Keep the seven required header names exactly as shown, even when using the English interface. The columns may appear in any order.

```csv
id,nama,tonase_basah_t,kadar_air_pct,al2o3_pct,rsio2_pct,fe2o3_pct
A,Stockpile A,1000,10,50,4,10
B,Stockpile B,1000,20,44,7,12
```

| Column | Meaning | Input |
| :--- | :--- | :--- |
| `id` | Stockpile identifier | Unique, nonempty text |
| `nama` | Display name | Text |
| `tonase_basah_t` | Available wet mass | Tonnes, zero or greater |
| `kadar_air_pct` | Moisture by wet mass | At least 0 and below 100 |
| `al2o3_pct` | Alumina by dry mass | 0 to 100 |
| `rsio2_pct` | Reactive silica by dry mass | 0 to 100 |
| `fe2o3_pct` | Iron oxide by dry mass | 0 to 100 |
| `min_take_t` | Optional minimum withdrawal | WMT, defaults to zero |
| `max_take_t` | Optional maximum withdrawal | WMT, defaults to available stock |
| `cost_per_wmt` | Optional material rate | Nonnegative amount in a common currency per WMT |

Enter 12.5% as `12.5`. Use a decimal point and omit the percent sign. In Excel, use ordinary numeric cells. A percentage-formatted cell may store 12.5% as 0.125. The three oxide grades must sum to 100% or less.

Confirm that the laboratory reports reactive silica and that its moisture and oxide measurements use the bases above. The calculation depends on these assumptions.

### Set stockpile allocation limits

Select **Edit** on a stockpile or add the optional columns `min_take_t` and `max_take_t` to your CSV or workbook. Both values are wet tonnes per blend. A blank minimum means zero. A blank maximum allows all available stock. A positive minimum is mandatory, even if the optimizer would otherwise skip that stockpile. Set the maximum to zero to exclude a stockpile.

Try [limits.csv](samples/limits.csv) with the first example's targets. Stockpile A must supply 500 to 700 t and B can supply up to 600 t. The continuous blend takes 500 t from each. With 30 t trucks, A must supply at least 17 and at most 23 trips. If no whole number of loads fits the limits, Blendrift reports the conflict.

The stock overview still reports physical inventory. Projects with allocation limits use format version 2 so older builds cannot silently drop the limits. Use v0.2.0 or later to ensure these columns are applied.

## Compare two scenarios

Open [samples/Sandai.blendrift](samples/Sandai.blendrift) with **Open project**. On **Target**, calculate the blend with the saved inputs. Select **Compare** to keep this result as scenario A. For scenario B, enter `0.05` in the margin fields for alumina, reactive silica and moisture. Select **Compare A and B**.

Both scenarios allocate 70 trips. Scenario A reaches 15.001429% moisture, which exceeds the 15% limit even though both values would display as 15.00% at two decimal places. Scenario B shifts 14 trips to ROM 40 and brings moisture down to 14.946714%.

![Sandai comparison showing a moisture failure in scenario A and a passing result in scenario B](docs/screenshots/comparison.png)

The change column shows B minus A. When both scenarios have truck allocations, the comparison uses rounded loads. Otherwise it uses the continuous results for both. Choose **Restore A** or **Keep B** to export one result. Editing stock clears the comparison reference.

This example uses [published Sandai data and documented assumptions](samples/sandai.md). It illustrates the effect of rounding. The margin is specific to this example.

## Calculation method

Blendrift uses linear programming through `good_lp` and `microlp`. For a fixed target, it constrains the selected wet or dry mass, applies the stockpile allocation limits and checks the effective grade limits. By default, among feasible blends it minimizes excess alumina above the required minimum on a dry mass basis. Several allocations can share the same optimum.

For each stockpile, dry tonnes equal wet tonnes multiplied by `(1 − moisture / 100)`. The blend's oxide grades are weighted by dry tonnes. Moisture is weighted by wet tonnes.

Margins are measured in percentage points. A margin of 0.5 raises a minimum alumina limit of 47% to 47.5%. The same margin lowers a maximum reactive silica limit of 6% to 5.5%. Limits are inclusive. Quality checks use unrounded grades with a tolerance of 0.000001 percentage points.

With standard rounding, Blendrift divides the continuous blend's wet tonnage by truck capacity and rounds to the nearest whole trip. It distributes trips by the largest remainders of the stockpile quotas, subject to stock availability. It then recalculates the grades from the allocated loads. A failed quality check excludes the loading plan sheet from the Excel report.

If stock is insufficient, Blendrift reports the missing tonnage. If the grade constraints conflict, it shows one possible compromise and the remaining gaps. Review the assays and limits before adjusting a target.

## Projects, history and reports

| Action | What it saves |
| :--- | :--- |
| **Save project** | A `.blendrift` file with the stockpile data and current target inputs. Reopen it and calculate again to generate results. |
| **History** | A local record of each successful optimization, including the source filename, stockpile data, target, allocation and available trip counts. Open **Details** to inspect a result without changing the active project. |
| **Export Excel** | A workbook with the source data, summary, optimization and a loading plan when available and within quality and tonnage limits. The report uses the selected interface language. |

History timestamps use UTC. Records persist as unencrypted JSON under `%LOCALAPPDATA%\Blendrift\history`. Anyone with access to that folder can read the saved lab data and cost rates. The language preference is stored separately in `%LOCALAPPDATA%\Blendrift\language.txt`.

Blendrift leaves the imported file unchanged. Remaining stock in a report is a projection for that calculation. Confirm actual stock, truck payloads and shipment tolerances before using a plan in the field.

## Development

The Rust calculation engine lives in [src/domain](src/domain). [src/io](src/io) handles laboratory imports and Excel reports. The [egui interface](src/ui) uses [application state](src/app.rs) and [local history](src/history.rs).

Run the same checks used for the example calculations from the repository root.

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The [integration tests](tests) cover mass balance, quality limits, infeasible targets, trip rounding, file validation and workbook output. The application tests also cover project files, history and scenario comparison.

## License

Blendrift is released under the [MIT License](LICENSE). The Sandai example cites its [original publication](https://jurnal.untan.ac.id/index.php/JMHMS/article/download/57169/75676594676#page=3). Third-party dependencies retain their respective licenses.
