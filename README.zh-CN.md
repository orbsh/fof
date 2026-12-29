# FoF — Form of Figures

> **语言：** [English](README.md)（主版本） · 中文
>
> **AI 说明：** [llms.txt](llms.txt) · [llms.zh-CN.md](llms.zh-CN.md)

FoF 是一个独立的 Rust 数据可视化库：输入数据加一份声明式的类型化 spec，输出一幅图。它为 LLM 优先设计，围绕一套宽、正交、完备的外部接口组织。名字是对 Wilkinson《Grammar of Graphics》（GoG）的 X-o-X 致敬：GoG 是组装图形的语法，FoF 是图形最终呈现的形式（form）。

## 为什么要重新做一个，而不用现有的库

现有图表库优化的是"人对着友好 API 写代码"这件事。它们的外部接口大致是"spec 进、像素出，外加一个回调"：scale、刻度、mark 几何、hit testing、悬停与选中状态、渲染目标和时间都留在私有状态里。预设图表类型（`bar`、`line`、`pie`）把 mark、channel、scale、coordinate 的组合藏了起来，spec 的形状跟着库的 options 走，而不是跟着调用方能寻址、能检查的模型走。

这种接口形态会带来可预期的失败，在 fluxen 的图表模块（`g2chart`，fluxen ADR 0051、ADR 0053）里已经量过：options-patch API 没有整状态替换（删掉的键会残留）、legend 因为库的 legend 是 canvas scene 而只能在 HTML 里重画、series 靠颜色通道里的值个数推断、分组 transform 被限制在 layer 内、模块自己再维护一套状态模型。这些不是某个库的 bug，而是"spec 进、像素出"的必然结果。

AI 改变了经济学。胶水代码的成本塌陷，变得稀缺的是"每根轴都能从外部读写的模型"——一个模型，多种载体，一切可观、可注入。Agent、测试或编辑器必须能在不看像素的情况下问"到底画了什么"，不用模拟点击就能驱动 reader state，不改 spec 就能换渲染目标。计算模型留在库里的实现给不了这些；宿主要么放弃可寻址性，要么长出第二套状态模型。

复用现成引擎的门槛不是宽度不够：fluxen 里实际用到的封闭表面只有四种 mark、三种坐标，G2 的大部分能力根本没用上。缺的是可寻址性、带 schema 与大声校验的类型化 spec，以及把状态当数据。把模型握在自己手里，只借底层的像素与文字 kernel，得到的东西比包裹一个模型陌生的引擎更小也更完整。

所以 FoF 不是预设图表库，不是 3D / 力导向 / GIS 渲染器，也不是对 fluxen `g2chart` 模块的改造（那个模块原样保留、继续可用；集成以后通过一个薄 wasm Addon 模块来做）。

## Grammar of Graphics 的启发，以及 FoF 的偏离

Wilkinson 的《Grammar of Graphics》不把统计图形当作固定图表类型，而是当作一组正交部件的组合：数据表；变量到视觉通道（x、y、颜色、大小、形状）的映射；把数据域映射到屏幕范围的 scale；几何 mark；在数据上计算的 transform；坐标系统；facet。它对机器、尤其对 LLM 的优势在于：作者只声明语义映射（哪个字段进哪个通道），域、刻度和屏幕几何由引擎从数据推导。Vega-Lite 和 AntV G2 共享同一思路，模型也是在那里见过它。

GoG 是启发，不是法律。FoF 在四处偏离：

1. **状态是值。** 渲染输入永远是一份完整状态（spec、data、reader state），从不接 patch 或 merge 树。更新就替换整份状态，差分由引擎内部做，删掉的键不会残留。
2. **series 显式。** 分组/身份是声明出来的，绝不由颜色通道里恰好有几个值推断。legend 项、颜色、选中与事件身份都挂在这个一等对象上。
3. **展示轴与交互是 spec 里的数据。** 读者可以切换哪些坐标、mark、堆叠方式，mark 是否可选中、可刷选，都是声明出来的；引擎不自带这类默认。控制面也作为数据导出，宿主可以用自己的样式 token 画成 HTML，也可以画在 canvas 里。
4. **不藏数据相关的默认。** 引擎推导出的任何东西，要么由契约里的固定规则决定，要么写进 readout——没有自动 legend、没有自动 tooltip、没有 spec 没要求的"贴心"行为。

词汇遵循同样的立场：mark 用常识词（`bar`、`line`、`point`、`text`），不用 GoG 的字面名（`interval`…）；`area` 是 `line` 的显示风格（`line.fill`），不是独立 mark；通道是 `x`、`y`、`color`、`size`、`shape`、`text`；scale 为 `linear`、`log`、`sqrt`、`time`、`band`、`point`；坐标为 `cartesian`、`polar`；transform 是封闭的类型化集合（`filter`、`sort`、`aggregate`、`bin`、`window` 等数据变换，加上轴布局操作 `stack`/`dodge` 与视觉平滑 `line.smooth`）。v2（ADR 0110）把模型归到正交轴上：scale 变换（`sqrt`）、类别轴布局（`axis_layout.category_weights`/`unit_extent`）、显示风格（`line.fill`/`smooth`/`closed`）、唯一的 OKLCH `ColorScheme`（v1 调色板数组已删除，`Style.color_scheme` 默认 Morandi）、联动的 `TableModel`/`WorkspaceState`，以及 overlay/tooltip 导线原语。facet 与小多图一开始不是语法特性，而是几幅图在布局上的组合。

## 外部接口：八条缝与三个纯函数

FoF 暴露八条缝，每条都是一份纯数据契约：spec 入；data 入（按 id 组织的行，增量更新而非整份重发）；state 入/出（选中集、悬停、隐藏 series、覆盖项、坐标、堆叠模式、刷选范围）；events 出（带数据身份与指针上下文）；scene / introspection 出（scale、域、刻度、每个 mark 的几何、数据↔像素映射、hit-test 查询、draw readout）；paint 出（scene → paint list → canvas 2D、SVG 或 PNG，字体与文字度量由宿主提供）；style/theme 入（token 与字体，核心不含颜色字面量）；time 入（由数据与可注入时钟驱动的过渡）。

整个模型是三个纯函数，全部可以从外部调用：

    scene  = f(spec, data, reader_state)
    pixels = g(scene, backend)
    events = h(scene, pointer, reader_state)

正交性：data、encoding、scale、mark、coordinate、transform、layout、展示轴与交互各自独立变化；每一种组合要么能工作，要么带着原因被拒绝，绝不静默忽略。完备性：任何能改变画面的输入都在这几条缝里，没有状态藏在闭包里。

## 载体与 kernel

核心工作在类型化 Rust 值上，不依赖 `serde_json`。acc 是首选的线上载体，默认开启（`acc-carrier`）：闭合的 spec 和 reader state 走 schema 引导的类型化层（`AccWire`），`Data` 是一批自带 schema 的行式 `TypedRecords`，字段名和列类型只在批头写一次。JSON 文本是可选载体，放在 FoF 自己的 `json` feature 里——LLM 面向的形态、示例、golden 测试与 schema——它把 `Data` 序列化成紧凑的列式形态，而不是每行一个对象。JSON Schema 由同一份类型声明生成。

FoF 自己拥有模型——scale 与刻度算法、布局、mark 几何、hit testing、状态机、scene graph、schema。底层 kernel 借用：`kurbo`/`peniko` 管路径与颜色，`tiny-skia` 做 CPU 光栅，`ab_glyph` 做字形光栅（以后复杂整形需要时再用 `cosmic-text`），`image`/`png` 管 PNG 输出。字体与文字度量通过 paint 缝进入，因此 headless 与服务器端渲染都成立。

## 画图的方法

FoF 把类型化的 spec、数据和 reader state 变成 scene，再通过载体把 scene 画出来。核心调用是 `scene = f(spec, data, reader_state)`；另外两条纯缝是 `pixels = g(scene, backend)` 和 `events = h(scene, pointer, reader_state)`。spec 在渲染前会被校验，诊断信息带路径。最小的 JSON spec 类似这样：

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

JSON 数据是列式的：`ids` 固定行顺序，`columns[field]` 的每个数组与它并行；字段名每个列头只出现一次，而不是每行重复，传输更小。缺失的格子先放 `null` 占位，并在可选的 `missing` 映射（`列名 -> 行索引`）里列出，从而和显式 null 保持区别；解码器仍接受旧的 `{ "rows": [...] }` 形态作为迁移输入。`DataDelta` 的 `append`/`update` 使用同一列式对象，`remove` 仍是行 id 列表。在 acc 里同一份数据是一批行式 `TypedRecords`，schema 头是 `struct { id: str, fields: struct { <column>: <type>, ... } }`：行 id 留在字段命名空间之外（所以数据字段本身可以叫 `id`），列名和列类型只写一次，行是位置化的 struct document，没有逐格字段名和类型 tag。同种标量类型的列用 `bool`/`i64`/`u64`/`f64`/`str`；混合数字列统一转成 `f64`，非数字混合或含显式 null 的列退回 `variant`，缺失的格子把字段标成 optional。acc 是首选运行载体，JSON 仍作为可选的 `json` feature 提供。

一幅图由正交的部件组合出来，不存在图表类型枚举：

- **坐标**：只有 `cartesian`（x 映射到水平方向，y 映射到垂直方向）和 `polar`（x 映射到从顶部开始的顺时针角度，y 映射到半径）。通道翻转和方向调整是轴选项，不是新的坐标。
- **mark**：`bar`、`line`、`point`、`text`。`line` 画一条描边路径；它的显示风格有 `line.fill`（面积填充，始终是 30% alpha 的半透明色，上面叠完整颜色的描边）、`line.smooth`（默认开启：笛卡尔坐标用 Steffen 单调三次插值，极坐标用向心 Catmull-Rom）和 `line.closed`。没有 `area` mark；`rect`/`rule` 也不是二维 mark（热力图属于三维数据 mark，阈值线属于标注层）。
- **轴与 scale**：连续 scale 有 `linear`、`log`、`sqrt`、`time`；类别 scale 有 `band` 和 `point`。`axis_layout` 负责带权类别 band（`category_weights`）、单位径向范围（`unit_extent`）、band 间距（`band_occupancy`）、显式类别区间以及 `flip`（交换通道得到横向柱状图，不用重写 encoding）。饼图、玫瑰图、雷达图、环形图和横向柱状图都是极坐标/笛卡尔轴、加权轴/单位轴、stack/dodge 和四种 mark 的组合。
- **transform**：一组封闭的数据变换在编码前按顺序执行（`filter`、`sort`、`aggregate`、`bin`、`fold`、`window`、累积运算、`normalize`、`rank`、`zscore` 等）。`stack` 和 `dodge` 是轴布局操作，不是数据变换，且同一根轴上互斥。统计平滑是 transform，视觉平滑是 `line.smooth`。
- **展示和交互是数据**：`series` 显式声明分组；`presentation` 声明读者可以切换哪些坐标、mark 和堆叠方式；`interaction` 声明 select、hover、brush 和 tooltip。spec 里的初始选择只是推荐值，读者可以尝试其他组合，读者侧不相容的组合会回退到可绘制的 mark，而不是被当成非法数据拒绝。
- **填充与描边**是通用 surface 选项（`ReaderState.fill`/`stroke`、`WorkspaceAction::SetFill`/`SetStroke`、`ChartControls.fill`/`stroke`），带按 mark 的默认值：bar、point、text 默认填充；line 默认描边；bar 和 line 支持可选描边；line 的填充就是可选的面积风格。Addon 把它们放在当前 mark 的一个 `surface` 胶囊组里。
- **输出**：`build_scene_with` 生成包含 mark、scale、刻度、轴、controls、图例、hit testing、无障碍表格和数据↔像素映射的 scene。Rust 后端可以输出 SVG 或 PNG；`fof-wasm` 在浏览器里挂载 canvas 2D 图，`fof-leptos` 提供薄信号适配器。`examples/` 里有 JSON 例子；`examples/gallery/` 是固定布局的 YAML 画廊，带可直接打开的页面（bar、line、polar、radar、donut、aggregate 以及联动表格案例）。运行方式见 [examples/gallery/README.md](examples/gallery/README.md)。

## 数据变换

`transforms` 列表在编码前按顺序求值：

- **过滤谓词**：`compare`（`eq`/`ne`/`lt`/`le`/`gt`/`ge`）、`in`、`like`（支持 `ignore_case`）、`between`、`is_null`、`not_null`，以及 `and`/`or`/`not` 组合。
- **聚合与窗口**：带 `group_by` 的 `aggregate`，以及滚动 `window`（窗口大小、对齐、分组）；算子包括 sum、mean、min、max、median、quantile、variance/std_dev、count、count_distinct、first/last、range、product、mode；`smooth` 是按 series/分组做的统计平滑。
- **序列与累积**：`cumsum`、`cummax`、`cummin`、`cumprod`、`diff`、`lag`、`ewma`、`zscore`、`percent`、`normalize`，都可以按分组分区。
- **重塑与排名**：`bin`、`fold`（宽转长）、`rank`、`top_n`、`sample`、`limit`（带 offset）、`reverse`。
- **数值与清理**：`log`、`exp`、`round`、`clamp`、`fill`、`drop_null`。
- **表格投影**：`rename`、`select`、`drop`。
- **布局**：`stack`/`dodge` 是轴布局操作；`smooth` 是统计平滑，`line.smooth` 只是路径的视觉平滑。

## 配色

颜色只有一个来源：作为 `Style.color_scheme` 携带的 OKLCH `ColorScheme`（省略时默认 Morandi 风格的低彩度、中亮度方案）。旧的 `series_colors` 和 `sequential_colors` 调色板数组已经删除。一个 scheme 包含全局 lightness、chroma 和不回绕的 `hue_range`；类别角色覆盖；连续数据颜色的两个端点（`data.low`/`data.high`）；`overrides`；以及 hover、focus、selected 使用的 `highlight` 亮度/彩度增量。

- 类别颜色是生成的，不是枚举出来的：类别按确定顺序排序，在最小的 `2^n` 容量里占槽，通过固定种子哈希加线性探测落位，色相取区间内的槽中心值。类别集合没超过当前容量时分配保持稳定；容量翻倍时自动颜色可能整体改变（已接受这个代价）。显式 `overrides` 固定某个类别的颜色，绕过哈希和亮度/彩度限制。
- 连续数据颜色在 OKLCH 里从 `low` 插值到 `high`，超出 sRGB 时只降低 chroma 做 gamut mapping，并保留 alpha。
- 交互高亮色（hover、focus、selected）由基础 OKLCH 颜色按配置的亮度/彩度增量生成；显式的 style 高亮 token 仍然优先。
- 图例色块、mark 和宿主浮层使用同一份解析后的颜色。离散颜色通道即使没有声明 `series` 也会生成离散图例项；连续颜色导出 `ColorLegend` 数据。
- `WorkspaceState.color_scheme` 由 chart、controls 和图例共享；`SetColorScheme`、`SetColorOverride` 和 `SetColorParams` 更新它，`chart_style` 把它应用到图上。浏览器 Addon 的类别颜色选择器采用 fluxen 风格的 OKLCH 输入（色块加 `oklch(L C H)` 字面量，展开成 L/C/H 滑块和数值框）；宿主代码在边界处转换到 FoF 的 sRGB `Color` token。

## 样式 token

`Style` 是宿主控制的主题值：字体族/字号、文字/轴/网格/背景颜色、轴/描边/网格宽度、刻度长度和标签间距、点半径与 `size` 通道范围、环形图空心比例、选中/悬停/焦点高亮颜色，以及 OKLCH `ColorScheme`。`View`（宽、高和 `Margin` 四边）与字体从 paint 缝进入；核心不携带字体文件，也不做系统字体查找。Addon 把 CSS token（`--fg`、`--bg`、`--primary`、`--border-color` 等）映射进这组样式，`Style` 可以通过 JSON carrier 的 `style_to_json` / `style_from_json` 往返。

## 动态调整与交互

状态是值。一次更新替换完整的 `ReaderState` 或 `WorkspaceState`（或对 `WorkspaceAction` 做归约）；没有 options-patch 树，删掉的键不会残留。引擎内部做差分，返回新的 scene 和 control readout。`ReaderState` 覆盖坐标、mark、stack、隐藏 series、逐 series 颜色覆盖、fill/stroke、缩放、选中、悬停、刷选和键盘焦点。`controls` / `ChartControls` 报告可用的切换项、当前值、图例和颜色图例，宿主可以据此用 HTML 画控件，或把它们绑定到同一份状态。

- **内置浏览器控件**：每个 Addon 图表都在右上角齿轮后面挂设置面板（系列图例在顶部留白中的左上角）。面板从右侧滑出，集中放置通用的坐标/mark/stack 和 fill/stroke 切换、OKLCH 亮度/彩度、类别颜色选择器以及图例开关；点击面板外、失焦或按 Escape 会关闭面板。控件、图例和类别颜色变化时 canvas 做约 220ms 的交叉淡入（reduced motion 下跳过）。
- **事件**：`events: "deterministic"`（默认）只发布离散事件——select/activate、focus、提交后的 brush、legend_toggle、control 和表格事件——以及每次进入一行时的单个 `hover`；`events: "all"` 转发所有原始 wasm 事件，包括逐次 pointermove 的 hover 坐标和刷选预览；`off` 关闭宿主事件。`hover`、`leave` 和 `table_hover` 默认走 trailing debounce（100ms，可用 `options.hover_debounce_ms` 调整；行去重仍保持每个进入行只发一次；设为 `0` 关闭）；点击和键盘事件从不延迟。
- **缩放**：悬停连续笛卡尔轴时轴会高亮；滚轮以指针所在的数据值为锚点，在变换后的 scale 空间里缩放该轴（linear、log、sqrt、time 都保持锚点值不动）；双击重置悬停的轴。缩放状态在 `ReaderState.zoom` / `WorkspaceState.zoom`（`AxisZoom`、`SetZoom`），并发出 `zoom` 事件；只有缩放激活时 mark 才被裁剪到绘图区矩形内。
- **过渡**：图表通过行驱动的 `Transition`/`TransitionTiming`/`Easing` 和调用方提供的时钟（`Transition::at(elapsed_ms)`）让数据变化产生动画，支持进入/退出行和逐字段基线；`Transition::from_delta` 包装行增量；`MorphTransition` 在不同 spec 之间做几何变形。`fof-wasm` 暴露 `transition_*`/`morph_transition_*` 以及 JS 的 `playTransition`（promise、cancel、timeout、force-finish）；其他变更会取消活动过渡，过渡本身不发事件。
- **引导线与 tooltip**：tooltip 面向 guide 对象而不是 mark：笛卡尔 line/point 的 guide 横跨绘图区，带空心交点和跨系列对比项；bar 的 guide 延伸顶边，并用 OKLCH 高亮悬停的柱块；极坐标用径向类别 guide 或同心环。`TooltipLayout` 携带 guide 几何和对比数据供宿主渲染浮层；`OverlaySlot`/`OverlayEvent` 允许宿主在数据锚点挂载外部内容。

## 表格联动与工作区

表格是同一份数据上的兄弟视图，不是 chart mark 或坐标。`WorkspaceState` 持有共享数据、`shared_filter`、`selection`、`hover`、`focus`、`color_scheme`、共享展示覆盖（坐标、mark、stack、fill/stroke、brush、隐藏 series、缩放）、表格局部的 `TableViewState` 以及 `table_page_scope`。`TableModel`/`TableViewState` 从这份共享状态推导列投影/顺序、排序、分页和局部过滤；`TableQuery`、`RowPage` 和 `TableSource` trait 提供服务端分页接缝，内存里的 `Data` 实现相同的局部语义。

- 共享操作同时驱动两个视图：共享过滤、按 row id 的选中/悬停/焦点（选中跨分页保留）、单元格编辑（`EditCell`）写入共享数据集并被 chart 和 table 同时观察，`ApplyDelta`/`SetData` 原子更新数据集并裁剪已删除的选中项。
- 表格排序、列投影和分页默认是视图局部的：表格排序不会改变 line 的路径顺序，分页也不会截断图表。打开 `table_page_scope`（`SetTablePageScope`）才会显式把图表限制在当前表格页。
- `WorkspaceState::reduce(action)` 返回下一个状态加 effects；辅助方法 `chart_spec`、`chart_style`、`chart_reader_state`、`chart_scene`、`chart_view`、`overlay_slots`、`controls` 和 `table_controls` 从同一份状态推导两个视图。`fof-leptos` 把它包成 `WorkspaceSignal`；wasm 暴露 `workspace_reduce`、`workspace_table_model`、`workspace_chart_view`、`workspace_controls`、`workspace_table_controls` 和 `table_model`。
- 浏览器 Addon 里，`options.table` 打开表格显示模式：可排序表头、跨列局部过滤（数值按相等比较）、分页大小选择、列可见性、内联单元格编辑、行悬停/选中/翻页事件以及 page-scope 开关。一个案例可以在表格上方渲染配套图表；表格的过滤/分页/page-scope/选中/悬停/编辑事件和图表悬停/选中都通过共享 workspace 流转（见 `trend-table` 画廊案例）。

## 无障碍与静态导出

`AccessibleTable` 是当前 scene 和交互状态的纯 readout：列、行、行 id、选中/悬停/焦点标记、摘要和标量标签。宿主可以把它渲染成辅助表格，也可以用 `to_csv`、`to_markdown`、`to_html` 导出（包含转义）；wasm 暴露 `accessible_table`、`csv`、`markdown`、`html`。键盘导航使用同一份状态模型：`key` 事件移动焦点和选中，`ReaderState.focus` 可在 controls、scene readout 和无障碍表格里观察。静态输出有 `to_svg` / `to_svg_with_legend` / `to_svg_with_legend_wrapped`，以及 `png` feature 下的 `to_png` / `to_png_scaled` 和 legend 换行变体；PNG 文字使用调用方提供的字体数据，因此 headless 渲染不依赖系统字体。

## 跨图联动与小多图

跨图联动用 `LinkSlot { fields, tuples }`：`link_slot_from_selection` 从选中行提取 slot，`linked_rows` 在另一幅 scene 里解析匹配的 row id，`state_with_link` 把 slot 应用到 reader state。slot 携带多字段元组而非单键，并经 `link_slot_to_json` / `link_slot_from_json` 按严格 JSON 往返；wasm 暴露 `link_slot`、`link_slot_text`、`link_parse`、`link_rows`、`apply_link` 供宿主驱动联动图。`small_multiples(spec, data, state, facet_field, view, GridLayout { columns, gap }, style)` 按 facet 字段把行拆成多个 `Panel`，返回一个 `Composition`，其中的 elements 和 mark 几何已平移到统一网格；它是独立 scene 的组合，不是新的图表类型。

## 校验、schema 与诊断

`validate(&Spec)` 返回由 `Diagnostic { path, code, message }` 组成的 `ValidationErrors`；路径是可读位置（如 `data.rows[0].fields.sales`、`encoding.y.field`），`Code` 是稳定的 `snake_case` 词表，覆盖空/重复 row id、非 map/非标量行字段、非有限数字、未知/缺失/null 字段、scale 兼容性、transform 要求和交互约束。wasm 的 `validate` 导出返回同样的 JSON 诊断。可选 `schema` feature 下，`spec_schema()` 和 `state_schema()` 导出闭合语法和 reader state 的 JSON Schema（wasm 也暴露）；`acc_json_spec` 桥描述列式 JSON 形态，供使用 acc 直转 JSON 文本转换器的宿主使用。

## 浏览器 Addon 与 wasm 接口面

浏览器模块遵循 Addon 契约 `mount(el, data, host, options) -> ctx`、`update(ctx, data)`、`apply(ctx, delta)`、`resize(ctx, w, h)`、`unmount(ctx)`。除渲染外，`fof-wasm` 还导出 hit testing（`mark_hit`、`mark_hits`、`axis_hit`、`legend_hit`、`legend_hit_wrapped`、`legend_click`、`legend_click_wrapped`）、数据↔像素查询（`pixel_at_value`、`value_at_pixel`、`pixel_at_label`、`polar_pixel_at`、`polar_pixel_at_label`、`label_at_pixel`）、内省（`scene_json`、`state_json`、`color_legend`、`context_controls`、`overlay_slots`、`tooltip`）、过渡（`transition_start`、`transition_delta`、`morph_transition_start`、`transition_at`、`transition_cancel` 以及 JS 的 `playTransition`）、静态导出（`svg`、`png`、`png_scaled`、`markdown`、`html`、`csv`）、表格/workspace 视图和上面的 link 辅助函数。事件发布级别（`off`、`deterministic`、`all`）和 hover debounce 在 Addon mount 时配置。

## 状态与历史

FoF 0.2.0 是第一个打 tag 的版本；v2 语法和工作区模型是当前主线。逐里程碑的更新历史放在 [HISTORY.zh-CN.md](HISTORY.zh-CN.md)（English: [HISTORY.md](HISTORY.md)）；当前总账在 [PLAN.md](PLAN.md) 和 [PLAN-v2.md](PLAN-v2.md)，架构裁决在 [docs/decisions/](docs/decisions/)。示例在 [examples/](examples/)，固定布局的 acc 画廊在 [examples/gallery/](examples/gallery/)；核心 crate 是 `crates/fof`。
