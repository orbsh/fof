# FoF 使用说明（给 AI 编写者）

本文件面向为 FoF **编写图表规格**的人（不管你是人还是模型）——即可视化 spec 的生产者。FoF（Form of Figures）是独立的 Rust 可视化库，模型是三个纯函数：`scene = f(spec, data, reader_state)`、`pixels = g(scene, backend)`、`events = h(scene, pointer, reader_state)`。所有能改变画面的输入都在这三个值里，没有隐藏的图表选项状态。设计理由在 `docs/decisions/`；可运行案例在 `examples/` 与 `examples/gallery/`；精确的 JSON Schema 由 `schema` feature 导出（`spec_schema()` / `state_schema()`）。

## 1. 最小图表

一张图是数据加一份正交的 spec。JSON 柱状图：

```json
{
  "coordinate": "cartesian",
  "mark": "bar",
  "encoding": {
    "x": { "field": "month", "scale": "band" },
    "y": { "field": "sales", "scale": "linear" }
  },
  "data": {
    "ids": ["r1", "r2"],
    "columns": {
      "month": ["Jan", "Feb"],
      "sales": [12, 18]
    }
  }
}
```

JSON 的 `Data` 是列式：`ids` 固定行顺序，每个 `columns[field]` 数组与它平行，字段名只在列头出现一次而不是每行一次。缺失格用 `null` 占位，并用可选的 `missing: { "<column>": [rowIndex, ...] }` 标出；这样“缺失”与显式 `null` 保持区分。完整表不带 `missing`。解码器仍接受旧的 `{ "rows": [{ "id": ..., "fields": {...} }] }` 作为迁移输入；序列化永远输出列式。

`DataDelta` 的 `append`/`update` 用同样的列式对象，`remove` 仍是行 id 列表；输入时 `append`/`update` 兼容旧行数组。acc 是首选运行时载体且默认开启（`acc-carrier`）：其中 `Data` 是自带 schema 的按行 `TypedRecords` 批，头部 schema 为 `struct { id: str, fields: struct { <column>: <type>, ... } }`。JSON 是可选 `json` feature，用于 spec、示例、测试和面向 LLM 的文本。

## 2. 语法

| 部分 | 是什么 |
|:--|:--|
| `coordinate` | `cartesian`（x 横向、y 纵向）或 `polar`（x 从顶部顺时针为角度，y 为半径）。轴翻转/朝向属于 `axis_layout`，不是新的坐标系。 |
| `mark` | `bar`、`line`、`point`、`text`。没有 `area` mark，面积是 `line.fill`；`rect`/`rule` 不是二维 mark（热力格留给三维数据 mark，参考线归标注层）。 |
| `encoding` | 通道：`x`、`y`、`color`、`size`、`shape`、`text`；每个映射 `field` 与 scale。 |
| scale | 连续 `linear`、`log`、`sqrt`、`time`；分类 `band`、`point`。 |
| `series` | 显式分组/身份（`{ "field": "region" }`）；绝不根据颜色通道里恰好有几个值来推断系列。 |
| `axis_layout` | 分类带权重（`category_weights`）、单位径向长度（`unit_extent`）、带间隙（`band_occupancy`）、显式分类区间和 `flip`（不重写 encoding 就得到横向柱）。 |
| line 显示样式 | `line.fill`（面积填充，始终半透明并在上面画全色描边）、`line.smooth`（默认 true：笛卡尔坐标走 Steffen 单调三次，极坐标走向心 Catmull-Rom）、`line.closed`。 |
| `transforms` | 封闭的有类型数据变换，编码前按顺序执行（见 §3）。 |
| `presentation` / `interaction` | 写进 spec 的数据：读者可以切换哪些坐标、mark、堆叠方式、fill/stroke；是否启用 select、hover、brush、tooltip 以及使用哪种 guide。 |

组合由正交部件拼出来，不是图表类型枚举：饼图/玫瑰图/环图用 `polar` 加 `axis_layout`/`mark`；雷达图用极坐标 point/line 加加权/单位布局；横向柱用 `axis_layout.flip`。统计平滑是 transform（`smooth`）；`line.smooth` 只是路径的视觉平滑。`stack` 和 `dodge` 是轴布局操作（同一轴互斥），不是行变换。

填充与描边是通用表面选项（`ReaderState.fill`/`stroke`、`WorkspaceAction::SetFill`/`SetStroke`、`ChartControls.fill`/`stroke`）。默认：bar/point/text 填充，line 描边；bar 与 line 可选描边；line 的填充是可选的面积样式。Addon 把它们放在当前 mark 对应的一个 `surface` 组里。

## 3. 数据变换

`transforms` 在编码前按列表顺序执行：

- **过滤谓词**：`compare`（`eq`/`ne`/`lt`/`le`/`gt`/`ge`）、`in`、`like`（支持 `ignore_case`）、`between`、`is_null`、`not_null`，以及 `and`/`or`/`not`。
- **聚合与窗口**：带 `group_by` 的 `aggregate`，滚动 `window`（大小、对齐、分组）；算子包含 sum、mean、min、max、median、quantile、variance/std_dev、count、count_distinct、first/last、range、product、mode。`smooth` 是按 series/分组的统计变换。
- **序列与累积**：`cumsum`、`cummax`、`cummin`、`cumprod`、`diff`、`lag`、`ewma`、`zscore`、`percent`、`normalize`；可选分组分区。
- **重塑与排名**：`bin`、`fold`（宽转长）、`rank`、`top_n`、`sample`、`limit`（带 offset）、`reverse`。
- **数值与清理**：`log`、`exp`、`round`、`clamp`、`fill`、`drop_null`。
- **投影**：`rename`、`select`、`drop`。
- **布局**：`stack` 与 `dodge`（轴操作）不属于数据变换；`smooth` 与 `line.smooth` 是不同层。

## 4. 状态、交互与联动视图

状态是完整值，不是 options patch。更新替换整个 `ReaderState` 或 `WorkspaceState`（或归约一条 `WorkspaceAction`），所以删掉的键不会残留。`ReaderState` 携带 coordinate、mark、stack、隐藏系列、逐系列颜色覆盖、fill/stroke、zoom、selection、hover、brush 和键盘焦点。`controls` / `ChartControls` 把可用开关、当前值、图例和连续颜色图例作为数据导出，宿主可以用自己的 HTML 画控件或绑定同一份状态。

- **事件**：`events: "deterministic"`（默认）发布离散事件（select/activate、focus、提交的 brush、legend_toggle、control/table 事件）以及每进入一行一次 `hover`；`events: "all"` 转发包含每次移动坐标与 brush 预览的原始事件；`off` 关闭宿主事件。hover/leave/table_hover 默认尾部防抖（100 ms，`options.hover_debounce_ms`；行去重保证每进入一行一次；`0` 关闭）；点击和键盘事件不延迟。
- **缩放**：悬停连续笛卡尔轴高亮它；滚轮在变换后的 scale 空间围绕指针数据值缩放该轴；双击重置悬停轴。只有 zoom 激活时 mark 才裁剪到绘图区矩形。
- **过渡**：按行驱动的 `Transition` / `TransitionTiming` / `Easing`，时钟由调用方提供（`Transition::at(elapsed_ms)`），包含进入/退出行的逐字段基线；`Transition::from_delta` 包装行增量；`MorphTransition` 跨不同 spec 变形几何。其他修改会取消活动过渡；过渡不发事件。
- **Guide 与 tooltip**：tooltip 面向 guide 对象（笛卡尔 line/point guide、bar 顶边 guide、极坐标径向/同心 guide）。`TooltipLayout` 携带 guide 几何与跨系列比较数据供宿主绘制 overlay；`OverlaySlot` / `OverlayEvent` 允许在数据锚点挂外部内容。
- **表格与 workspace**：`WorkspaceState` 持有共享数据、`shared_filter`、`selection`、`hover`、`focus`、`color_scheme`、共享显示覆盖、表内 `TableViewState` 和 `table_page_scope`。`TableModel` / `TableViewState` 派生列投影、排序、分页和本地过滤；`TableQuery`、`RowPage` 和 `TableSource` trait 是服务端分页接缝。共享操作同时作用于图和表；表排序/分页默认只影响表视图，只有 `table_page_scope` 才让图跟随当前页。`ApplyDelta` / `SetData` 原子更新共享数据并清理已删行的选中状态。
- **联动图与小多图**：`LinkSlot { fields, tuples }` 携带多字段联动（`link_slot_from_selection`、`linked_rows`、`state_with_link`，并通过 `link_slot_to_json` / `link_slot_from_json` 按严格 JSON 往返）。`small_multiples(spec, data, state, facet_field, view, GridLayout { columns, gap }, style)` 按 facet 字段拆行成多个 `Panel`，返回已平移到统一网格的 `Composition`。

## 5. 颜色与样式

颜色只有一个来源：`Style.color_scheme` 里的 OKLCH `ColorScheme`（默认接近 Morandi 的低彩度、中亮度）。它包含全局 lightness/chroma、不环绕的 `hue_range`、分类角色覆盖、连续颜色的 `data.low`/`data.high`、`overrides`，以及 hover/focus/selected 的亮度/彩度高亮增量。分类颜色是确定性生成的：分类排序后占用最小的 `2^n` 容量槽，用固定种子哈希加线性探测，取槽中心色相；显式 `overrides` 固定某个分类颜色。连续颜色在 OKLCH 中插值，只在超出色域时降低 chroma。高亮颜色由基础色派生；显式 style 高亮 token 优先。旧的 `series_colors` / `sequential_colors` 数组已删除。

`Style` 还携带字体族/字号、文字/轴/网格/背景颜色、轴/描边/网格宽度、刻度长度和标签间距、点半径与 `size` 范围、环图空心比例、选中/悬停/焦点高亮色。`View`（宽、高、`Margin` 四边）与字体从 paint 缝进入；核心不携带字体文件，也不查找系统字体。`Style` 通过 JSON 的 `style_to_json` / `style_from_json` 往返。

## 6. 校验、schema 与桥接

`validate(&Spec)` 返回 `ValidationErrors`（`Diagnostic { path, code, message }` 的列表）。`path` 是可读位置（如 `data.rows[0].fields.sales`、`encoding.y.field`）；`Code` 是稳定的 `snake_case` 词表，覆盖空/重复 row id、非 map/非标量字段、非有限数字、未知/缺失/null 字段、scale 兼容性、transform 要求和交互约束。wasm 的 `validate` 导出返回同样的 JSON 诊断。

可选 `schema` feature 下，`spec_schema()` 和 `state_schema()` 导出闭合语法和 reader state 的 JSON Schema。acc JSON 桥函数是 `acc_json_spec_from_descriptor`、`acc_json_spec`、`acc_json_state_spec` 以及 `style_to_json` / `style_from_json`，它们描述供 acc 直转 JSON 文本转换器使用的 JSON 形态。acc 二进制 `Data` wire 是 `TypedRecords` 批；JSON 是列式。运行时/wire 优先 acc，示例、调试和 LLM 文本用 JSON。

## 7. 浏览器 Addon 与 wasm 接口面

浏览器模块遵循 Addon 契约：`mount(el, data, host, options) -> ctx`、`update(ctx, data)`、`apply(ctx, delta)`、`resize(ctx, w, h)`、`unmount(ctx)`。`apply` 应用行增量；`update` 替换完整图表状态。

`fof-wasm` 导出：

- **Hit testing**：`mark_hit`、`mark_hits`、`axis_hit`、`legend_hit`、`legend_hit_wrapped`、`legend_click`、`legend_click_wrapped`。
- **数据 ↔ 像素**：`pixel_at_value`、`value_at_pixel`、`pixel_at_label`、`polar_pixel_at`、`polar_pixel_at_label`、`label_at_pixel`。
- **内省**：`scene_json`、`state_json`、`color_legend`、`context_controls`、`overlay_slots`、`tooltip`。
- **过渡**：`transition_start`、`transition_delta`、`morph_transition_start`、`transition_at`、`transition_cancel`（JS 的 `playTransition` 提供 promise/取消/超时/强制完成）。
- **静态与辅助输出**：`svg`、`png`、`png_scaled`、`markdown`、`html`、`csv`、`accessible_table`；PNG 文字使用调用方提供的字体数据。
- **表格/workspace/联动**：`workspace_reduce`、`workspace_table_model`、`workspace_chart_view`、`workspace_controls`、`workspace_table_controls`、`table_model`、`link_slot`、`link_slot_text`、`link_parse`、`link_rows`、`apply_link`。

`AccessibleTable` 是 scene 与交互状态的纯 readout（列、行、id、选中/悬停/焦点标记、摘要和标量标签）；`to_csv`、`to_markdown`、`to_html` 包含转义。键盘 `key` 事件在行间移动焦点和选中，并更新 `ReaderState.focus`。静态 SVG 辅助有 `to_svg`、`to_svg_with_legend`、`to_svg_with_legend_wrapped`；PNG 辅助有 `to_png`、`to_png_scaled` 及 legend 换行变体。

Addon 的设置面板在右上角齿轮后（系列图例在左上角）；通用坐标/mark/堆叠与 fill/stroke 开关、OKLCH 颜色选择器和图例开关见 §4。hover 防抖和事件级别（`off`、`deterministic`、`all`）是 mount 选项。

## 8. 去哪里看

- spec/data 示例：`examples/*.json`、`examples/gallery/cases/*.yaml`（固定布局 gallery）和 `examples/gallery/README.md`。
- 架构决策：`docs/decisions/`（尤其 0111：二维 mark 去掉 `rect`/`rule`；0112：acc `TypedRecords` 数据与列式 JSON）。
- 构建/测试：`cargo test -p fof --features schema,png,acc-carrier,json`；wasm 在 `crates/fof-wasm`。
- 在 fluxen 中，FoF Addon（`assets/modules/fof/`）从数据槽挂载图表，从 updates 列表槽应用行增量；宿主交互事件路由到 sink。
