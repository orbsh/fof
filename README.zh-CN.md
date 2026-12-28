# FoF — Form of Figures

> **语言：** [English](README.md)（主版本） · 中文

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

词汇遵循同样的立场：mark 用常识词（`bar`、`line`、`point`、`text`），不用 GoG 的字面名（`interval`…）；`area` 是 `line` 的显示风格（`line.fill`），不是独立 mark；通道是 `x`、`y`、`color`、`size`、`shape`、`text`；scale 为 `linear`、`log`、`sqrt`、`time`、`band`、`point`；坐标为 `cartesian`、`polar`；transform 是封闭小集合（`filter`、`sort`、`aggregate`，加上布局类的 `stack`、`dodge`、`smooth`）。v2（ADR 0110）把模型归到正交轴上：scale 变换（`sqrt`）、类别轴布局（`axis_layout.category_weights`/`unit_extent`）、显示风格（`line.fill`/`smooth`/`closed`）、唯一的 OKLCH `ColorScheme`（v1 调色板数组已删除，`Style.color_scheme` 默认 Morandi）、联动的 `TableModel`/`WorkspaceState`，以及 overlay/tooltip 导线原语。facet 与小多图一开始不是语法特性，而是几幅图在布局上的组合。

## 外部接口：八条缝与三个纯函数

FoF 暴露八条缝，每条都是一份纯数据契约：spec 入；data 入（按 id 组织的行，增量更新而非整份重发）；state 入/出（选中集、悬停、隐藏 series、覆盖项、坐标、堆叠模式、刷选范围）；events 出（带数据身份与指针上下文）；scene / introspection 出（scale、域、刻度、每个 mark 的几何、数据↔像素映射、hit-test 查询、draw readout）；paint 出（scene → paint list → canvas 2D、SVG 或 PNG，字体与文字度量由宿主提供）；style/theme 入（token 与字体，核心不含颜色字面量）；time 入（由数据与可注入时钟驱动的过渡）。

整个模型是三个纯函数，全部可以从外部调用：

    scene  = f(spec, data, reader_state)
    pixels = g(scene, backend)
    events = h(scene, pointer, reader_state)

正交性：data、encoding、scale、mark、coordinate、transform、layout、展示轴与交互各自独立变化；每一种组合要么能工作，要么带着原因被拒绝，绝不静默忽略。完备性：任何能改变画面的输入都在这几条缝里，没有状态藏在闭包里。

## 载体与 kernel

核心工作在类型化 Rust 值上，不依赖 `serde_json`。JSON 文本是一等载体——LLM 面向的形态、示例、golden 测试与 schema——放在 FoF 自己的可选 `json` feature 里。acc 二进制载体是可选的（`acc-carrier`），对应两类数据：闭合 spec 走 schema 引导的类型化层（`AccWire`），开放行记录走自描述的值层。JSON Schema 由同一份类型声明生成。

FoF 自己拥有模型——scale 与刻度算法、布局、mark 几何、hit testing、状态机、scene graph、schema。底层 kernel 借用：`kurbo`/`peniko` 管路径与颜色，`tiny-skia` 做 CPU 光栅，`ab_glyph` 做字形光栅（以后复杂整形需要时再用 `cosmic-text`），`image`/`png` 管 PNG 输出。字体与文字度量通过 paint 缝进入，因此 headless 与服务器端渲染都成立。

## 当前状态

项目处于创立阶段；总账是 [PLAN.md](PLAN.md)，裁决拆分在 [docs/decisions/](docs/decisions/) 下。

- M1 已落地：类型化 spec（内联 `data.rows`；mark 为 `bar`/`line`/`area`/`point`；笛卡尔坐标；`linear`/`band`/`point` scale；封闭 transform 集合；显式 series），带路径的校验诊断，以及 `schema` feature 下的 JSON Schema 导出（ADR 0007）。
- M2 已落地：transform 执行（`filter`、`sort`、`aggregate`）、scale 与刻度、坐标轴与标签、mark 几何、带 scale/axis/mark 读数的 scene graph、SVG 后端与 PNG 后端（`tiny-skia` + `ab_glyph`，feature `png`；`to_png(scene, font_bytes)`）（ADR 0008）。`shape` 与连续颜色 scale 在 M7 之前明确拒绝（ADR 0013）；`stack` 在 M3 作为布局状态处理。
- M3 已落地：按 id 的原子行增量（`DataDelta` append/update/remove）、spec 上的 `Presentation` 声明（读者可切换的坐标、mark、堆叠模式）、`ReaderState`（坐标、mark、堆叠、隐藏 series、逐 series 颜色覆盖）与规范构建 `build_scene_with(spec, data, state, view, style)`；scene 导出 `controls` 读数（可用切换、当前选择、legend 项）；竖向/横向柱状堆叠（ADR 0009）。
- M4 已落地：spec 上的 `interaction` 声明（单选/多选、悬停、线性轴 range brush）、`ReaderState` 的选中/悬停/刷选及按 data 裁剪规则、scene hit testing（`hit_test`/`hit_test_all`）与线性 data↔pixel 映射、`events(scene, pointer, state)` 为悬停/离开/点击/刷选产出带 row 身份的 event、mark 的 selected/hovered 标记及可选高亮 style token（ADR 0010）。
- M5 已落地：`crates/fof-wasm` wasm 载体与 canvas 2D 后端（`mount`/`apply`/`update`/`resize`/`unmount`、按 DPR 缩放绘制 paint list、经 `events` 接指针事件、`host.send` 上行），以及薄的 fluxen Addon 模块（`assets/modules/fof`，示例 `34.fof.addon.yaml`）；在无头 Chromium 中按 bar、line-series、aggregate 三个示例做过像素/增量/指针一致性检查（ADR 0011）。
- M6 已落地：acc 二进制载体（`acc-carrier`，`AccWire` 帧 + 开放行记录走 acc 值层）与 JSON 文本载体（`json`）；`theta`/`polar` 坐标（饼图/玫瑰柱、径向点/线/面积、wedge 几何与 hit testing）；smooth 移动平均、dodge、面积堆叠与负值柱堆叠；small multiples 组合与 `to_svg`/`to_png`（ADR 0012）。
- M7 已落地：`log` scale（x/y/连续颜色，正值校验，十的幂刻度）、基于 `Style.series_colors` 的连续线形/对数颜色渐变、point 的 `shape` 通道（circle/square/triangle/diamond 映射，导出 `Scene.shapes`）、逐 series 混合 mark 覆盖与按 mark 的 scale 校验（ADR 0013）。
- M8 已落地：笛卡尔网格（`Style.grid_color`/`grid_width`）、极坐标轴与网格装饰（外环、角向/径向刻度与标签、可选辐条/网格环、`Scene.polar_axes` 读数）、theta 的 `Style.donut_hole` 环形内径（ADR 0014）。
- M9 已落地：`text` mark 与 `text` 通道（`Geometry::Text`）（ADR 0015）；`rect`/`rule` 已由 ADR 0111 从 2D mark 词汇移除（热力图留给三维数据 mark；参考线属于标注层）。
- M10 已落地：UTC 日期 `time` scale（ISO-8601 字符串或 epoch 毫秒；小时/日/月/年日历刻度；`scale_requires_time` 校验）（ADR 0016）。
- M11 已落地：显式顺序色板 token（`Style.sequential_colors`）与极坐标标签防碰撞布局（按方向选 anchor、沿径向/射线推出、`PolarTick.label_at`/`label_anchor` 读数）（ADR 0017）。
- M12 已落地：行驱动的 `Transition`/`TransitionTiming`/`Easing` 与调用方时钟（`Transition::at(elapsed_ms)`；数值行字段插值，duration 0 直接返回目标帧）（ADR 0018）。
- M13 已落地：本地值槽的跨图联动（`LinkSlot`、`link_slot_from_selection`、`linked_rows`、`state_with_link`）（ADR 0019）。
- M14 已落地：过渡中的进入/退出行的处理（仅目标帧的行数值字段从零增长，仅源帧的行数值字段缩为零并在目标帧消失；目标帧保持精确）（ADR 0020）。
- M15 已落地：`fof-wasm` 的联动绑定（`link_slot`、`link_rows`、`apply_link`；本地槽 JS 形态 `{ field, values }`/`null`；严格标量解析、原子重建、不发事件；parity 页面加第三个 host）（ADR 0021）。
- M16 已落地：`fof-wasm` 的过渡绑定（`transition_start`、`transition_at -> bool`、`transition_cancel`；调用方时钟、完成时提交目标文档、其他变更取消活动过渡、不发事件；parity 页面加第四个 host）（ADR 0022）。
- M17 已落地：多字段联动槽（`LinkSlot { fields, tuples }`、`LinkSlot::single`、整元组精确匹配；wasm `link_slot(id, fields)` 接受单字段字符串或字段数组，统一 `{ fields, tuples }` 形态；parity 页面加多字段检查）（ADR 0023）。
- M18 已落地：JS 过渡计时器包装（`crates/fof-wasm/js/transition.js`，`playTransition(wasm, ctx, payload, scheduler?)`，promise/cancel 与可注入 scheduler；parity 页面假 scheduler 检查）（ADR 0024）。
- M19 已落地：持久化联动槽文本（`link_slot_to_json`/`link_slot_from_json` 严格 `{ fields, tuples }`、`LinkSlot::validate`；wasm `link_slot_text`/`link_parse`，`link_rows`/`apply_link` 接受 token 文本；parity 页面 token 检查）（ADR 0025）。
- M20 已落地：逐字段过渡进/出基线（`TransitionBaselines { enter, exit }`、`Transition::with_baselines`，wasm `transition_start` 可选 `baselines`；parity 页面基线检查）（ADR 0026）。
- M21 已落地：过渡的 `DataDelta` 便捷包装（`Transition::from_delta`、wasm `transition_delta`、JS `playTransition` 自动识别 delta payload；parity 页面 delta 检查）（ADR 0027）。
- M22 已落地：过渡中的时间字符串插值（ISO 时间字符串按 UTC 毫秒插值，中间帧输出规范字符串，端点保持原样，时区偏移归一到 UTC；其他非数值不匹配仍拒绝）（ADR 0028）。
- M23 已落地：acc 直转 JSON 文本桥（`acc-carrier` 下 `acc_typed_from_descriptor`、`acc_typed_spec`、`acc_typed_state_spec`；枚举/元组/值区域映射为 `Variant`；`tests/m23.rs` 经 acc 直转转换器往返验证）（ADR 0029）。
- M24 已落地：由场景几何自动推断过渡基线（`TransitionBaselines::from_scene` 对数值字段取连续 x/y/size 域下界；跳过离散 scale 与时间字符串）（ADR 0030）。
- M25 已落地：几何路径变形原语（`Geometry::morph` 支持 Rect/Circle/Wedge/Text/Polyline/Polygon，点数不同按弧长重采样，跨变体按闭合多边形变形）（ADR 0031）。
- M26 已落地：跨 mark 场景变形（`Element::morph` 与 `Scene::morph` 按序配对 marks/elements，变形几何与绘制，采用目标元数据，尺寸或数量不匹配时拒绝）（ADR 0032）。
- M27 已落地：`MorphTransition` 不同非数据 spec 的过渡包装（共用缓动/计时辅助，端点帧精确，构造时校验可变形性）（ADR 0033）。
- M28 已落地：fluxen 容器 wasm 构建步骤（Dockerfile 从固定 FoF commit `e945c69` 构建 `fof-wasm`，tarball 校验 sha256，配套 wasm-bindgen 0.2.130 CLI；部署产物目录 gitignore）（ADR 0034）。
- M29 已落地：`MorphTransition` 的 wasm/JS 绑定（新增 `morph_transition_start` 导出；`transition_at`/`transition_cancel` 同时驱动两类过渡；JS `playTransition` 接受 `{ morph: true, ... }` 并剥离标记；parity 90 项）（ADR 0035）。
- M30 已落地：JS 计时器包装的超时/强制完成（`playTransition` 可选 `options.timeout_ms` 与控制器 `finish()`；支持调度器 timeout 对或全局回退；适用行/delta/morph 三类 payload；parity 102 项）（ADR 0036）。
- M31 已落地：进行中的刷选拖拽预览（`PointerEvent::BrushPreview`/`Event::BrushPreview` 实时更新状态并发出 wasm `brush_preview` 事件；wasm 超过 4px 拖拽阈值即预览，松开提交 `brush`）（ADR 0037）。
- M32 已落地：tooltip 声明与布局（`interaction.tooltip { fields, title? }` 校验；确定性的 `tooltip_layout` 尺寸/位置/边界夹取；wasm `tooltip(ctx, row_id, x, y)` 导出；parity 106 项）（ADR 0038）。
- M33 已落地：坐标轴与图例命中测试（`Scene::hit_test_axis[_all]` 标签/刻度/基线；`Scene::legend_layout` + `Scene::hit_test_legend`；wasm `axis_hit`/`legend_layout`/`legend_hit`；parity 111 项）（ADR 0039）。
- M34 已落地：键盘导航与无障碍行焦点（`ReaderState.focus`/`Controls.focus`；`Key`/`key_event` 导航与 Enter/Space 激活；wasm `key(ctx, key, extend)` 与 `focus`/`activate` 事件；parity 115 项）（ADR 0040）。
- M35 已落地：场景快照 JSON 导出（场景/内省类型 `Serialize` 与纯标量行字段；`json` feature 下 `scene_to_json`；wasm `scene_json(ctx)`；parity 118 项）（ADR 0041）。
- M36 已落地：无障碍数据表读取（`AccessibleTable` / `Scene::accessible_table` 的 columns/rows/row_ids/summary；wasm `accessible_table(ctx)`；parity 120 项）（ADR 0042）。
- M37 已落地：`bin` 数据变换（`Transform::Bin { field, step, as }` 数值下界分箱写入输出字段；校验错误码；parity 122 项）（ADR 0043）。
- M38 已落地：`fold` 数据变换（`Transform::Fold { fields, key, value }` 宽表转长表，行 id 为 `row:field`，合并值字段 profile；校验错误码；parity 124 项）（ADR 0044）。
- M39 已落地：`window` 数据变换（`Transform::Window { field, size, op, as }` 按系列滚动 sum/mean/min/max/count；校验错误码；parity 126 项）（ADR 0045）。
- M40 已落地：图例点击切换（`toggle_legend` 隐藏系列切换与 `LegendToggle` 事件；wasm `legend_click(ctx, ...)` 与 `legend_toggle` 宿主事件；parity 131 项）（ADR 0046）。
- M41 已落地：wasm SVG 导出（`svg(ctx) -> string`，基于核心 `to_svg`，反映当前状态与样式；转义与 parity 134 项）（ADR 0047）。
- M42 已落地：焦点高亮绘制（可选 `Style.focus_color`、`MarkGeometry.focused`、selection > hover > focus 优先级；parity 136 项）（ADR 0048）。
- M43 已落地：`cumsum` 数据变换（`Transform::Cumsum { field, as }` 按系列累计求和；校验错误码；parity 138 项）（ADR 0049）。
- M44 已落地：wasm schema 导出（`spec_schema() -> string`、`state_schema() -> string`，基于核心 schemars；parity 140 项）（ADR 0050）。
- M45 已落地：wasm PNG 导出（`png(ctx, fontData) -> Uint8Array`，基于核心 `to_png`，字体数据由调用方提供；parity 143 项）（ADR 0051）。
- M46 已落地：wasm 校验导出（`validate(spec) -> { ok, diagnostics }`，基于核心 `validate`；parity 146 项）（ADR 0052）。
- M47 已落地：`normalize` 数据变换（`Transform::Normalize { field, group_by, as }` 分组求和占比；校验错误码；parity 148 项）（ADR 0053）。
- M48 已落地：`diff` 数据变换（`Transform::Diff { field, as }` 按系列相对上一行差值；校验错误码；parity 150 项）（ADR 0054）。
- M49 已落地：可访问表格交互状态（`selected_row_ids`、`hovered_row_id`、`focused_row_id`、`hidden_series`；parity 153 项）（ADR 0055）。
- M50 已落地：静态图例绘制（`Scene::legend_elements`、`to_svg_with_legend`、`to_png_with_legend`、wasm `svg_legend`/`png_legend`；parity 156 项）（ADR 0056）。
- M51 已落地：`limit` 数据变换（`Transform::Limit { count }` 在 sort/filter 后保留前 N 行；校验错误码 `invalid_limit_count`；parity 158 项）（ADR 0057）。
- M52 已落地：`rank` 数据变换（`Transform::Rank { field, order, group_by, as }` 分组序数排名；校验错误码；parity 160 项）（ADR 0058）。
- M53 已落地：缩放 PNG 导出（`Element::scaled`、`to_png_scaled`、`to_png_with_legend_scaled`、wasm `png_scaled`/`png_legend_scaled`；parity 163 项）（ADR 0059）。
- M54 已落地：`median` 聚合/窗口算子（`AggregateKind::Median` 用于 `aggregate` 与 `window`；数值校验；parity 165 项）（ADR 0060）。
- M55 已落地：`lag` 数据变换（`Transform::Lag { field, offset, as }` 按系列取前第 offset 行值；校验错误码；parity 167 项）（ADR 0061）。
- M56 已落地：`first`/`last` 聚合与窗口算子（`AggregateKind::First`/`Last`，aggregate 支持任意标量、window 取尾部窗口首尾值；parity 169 项）（ADR 0062）。
- M57 已落地：`variance`/`std_dev` 聚合与窗口算子（`AggregateKind::Variance`/`StdDev`，总体方差分母；parity 171 项）（ADR 0063）。
- M58 已落地：`count_distinct` 聚合与窗口算子（`AggregateKind::CountDistinct`，统计不同标量标签数；window 仅此算子允许非数值输入；parity 173 项）（ADR 0064）。
- M59 已落地：wasm 图元命中测试导出（`mark_hit` 顶层命中 / `mark_hits` 按绘制顺序返回，基于核心 hit 测试；parity 176 项）（ADR 0065）。
- M60 已落地：连续比例尺像素/数值映射（核心映射方法支持 log/time；wasm `pixel_at_value`/`value_at_pixel` 导出；parity 179 项）（ADR 0066）。
- M61 已落地：离散比例尺分类像素映射（band/point `pixel_at_label`/`label_at_pixel` 核心方法与 wasm 导出；parity 182 项）（ADR 0067）。
- M62 已落地：`rename` 数据变换（`Transform::Rename { from, to }`，schema 传播与校验错误码；parity 184 项）（ADR 0068）。
- M63 已落地：`window` 对齐方式（`Transform::Window` 可选 `align`：trailing 默认 / leading / centered；parity 186 项）（ADR 0069）。
- M64 已落地：`mode` 聚合与窗口算子（`AggregateKind::Mode`，取出现次数最多的原始值，并列取最先出现；parity 188 项）（ADR 0070）。
- M65 已落地：`select` 数据变换（`Transform::Select { fields }`，保留指定字段并投影 schema 与校验错误码；parity 190 项）（ADR 0071）。
- M66 已落地：wasm 有效状态导出（`state_json(ctx)` 返回当前 `ReaderState` JSON，默认字段省略；parity 193 项）（ADR 0072）。
- M67 已落地：`drop` 数据变换（`Transform::Drop { fields }`，删除指定字段并裁剪 schema 与校验错误码；parity 195 项）（ADR 0073）。
- M68 已落地：水平图例换行布局（`legend_layout_wrapped`/`legend_elements_wrapped`/`hit_test_legend_wrapped`/`toggle_legend_wrapped` 及 wasm `legend_*_wrapped` 导出；parity 198 项）（ADR 0074）。
- M69 已落地：`clamp` 数据变换（`Transform::Clamp { field, min, max, as }`，可选单边/双边边界与校验错误码；parity 200 项）（ADR 0075）。
- M70 已落地：`dedupe` 数据变换（`Transform::Dedupe { fields }`，按字段元组保留首行与校验错误码；parity 202 项）（ADR 0076）。
- M71 已落地：静态导出支持换行图例（`to_svg_with_legend_wrapped`/`to_png_with_legend_wrapped`/`to_png_with_legend_wrapped_scaled` 及 wasm `svg_legend_wrapped`/`png_legend_wrapped`/`png_legend_wrapped_scaled`；parity 204 项）（ADR 0077）。
- M72 已落地：`limit` 行偏移（`Transform::Limit { count, offset }` 可选 offset，校验不变；parity 206 项）（ADR 0078）。
- M73 已落地：`fill` 数据变换（`Transform::Fill { field, value, as }` 填充空值/缺失数值与校验错误码；parity 208 项）（ADR 0079）。
- M74 已落地：可访问表 CSV 导出（`AccessibleTable::to_csv`/`Scene::to_csv` 及 wasm `csv(ctx)`，RFC 4180 引号转义；parity 210 项）（ADR 0080）。
- M75 已落地：`drop_null` 数据变换（`Transform::DropNull { fields }`，丢弃空值/缺失行并更新 schema 完成状态；parity 212 项）（ADR 0081）。
- M76 已落地：`reverse` 数据变换（`Transform::Reverse`，反转当前行序；parity 214 项）（ADR 0082）。
- M77 已落地：`range` 聚合/窗口算子（`AggregateKind::Range`，最大值减最小值；parity 216 项）（ADR 0083）。
- M78 已落地：空值过滤谓词（`Predicate::IsNull`/`NotNull`，可与布尔子句组合；parity 218 项）（ADR 0084）。
- M79 已落地：`sample` 数据变换（`Transform::Sample { stride }`，确定步长降采样；parity 220 项）（ADR 0085）。
- M80 已落地：`product` 聚合/窗口算子（`AggregateKind::Product`，乘积归约；parity 222 项）（ADR 0086）。
- M81 已落地：`cummax`/`cummin` 累积极值变换（`Transform::Cummax`/`Cummin`，按 series 分组；parity 224 项）（ADR 0087）。
- M82 已落地：`cumprod` 累积乘积变换（`Transform::Cumprod`，按 series 分组；parity 226 项）（ADR 0088）。
- M83 已落地：窗口显式 `group_by` 分区（可选分组字段与 series 组合；parity 228 项）（ADR 0089）。
- M84 已落地：累积变换 `group_by` 分区（cumsum/cumprod/cummax/cummin 共用分区与校验辅助；parity 230 项）（ADR 0090）。
- M85 已落地：可访问表 Markdown 导出（`AccessibleTable::to_markdown`/`Scene::to_markdown` 与 wasm `markdown(ctx)`；parity 232 项）（ADR 0091）。
- M86 已落地：`diff`/`lag` 显式 `group_by` 分区（可选分组字段与 series 组合；parity 234 项）（ADR 0092）。
- M87 已落地：`in` 过滤谓词（`Predicate::In`，标量成员列表；parity 236 项）（ADR 0093）。
- M88 已落地：`like` 过滤谓词（`Predicate::Like`，锚定 `*`/`?` 通配符匹配；parity 238 项）（ADR 0094）。
- M89 已落地：`smooth` 显式 `group_by` 分区（可选分组字段与 series 组合；parity 240 项）（ADR 0095）。
- M90 已落地：`between` 数值范围过滤谓词（`Predicate::Between`，含端点上下界；parity 242 项）（ADR 0096）。
- M91 已落地：fluxen 集成（Addon 模块完整的主题/数据/增量/事件映射与流式 `row_delta` 示例；Dockerfile 钉住 FoF M90）（ADR 0097）。
- M92 已落地：`round` 数值变换（固定小数位，可原地或输出新字段；parity 244 项）（ADR 0098）。
- M93 已落地：`ewma` 变换（带 alpha 与 `group_by` 分区的指数移动平均；parity 246 项）（ADR 0099）。
- M94 已落地：`zscore` 变换（按组标准化；normalize/rank/zscore 共享 group_by 重复校验；parity 248 项）（ADR 0100）。
- M95 已落地：`like` 谓词 `ignore_case` 选项（可选 Unicode 小写通配匹配；parity 250 项）（ADR 0101）。
- M96 已落地：`percent` 变换（按 `group_by` 计算组内占比百分比；parity 252 项）（ADR 0102）。
- M97 已落地：HTML 可访问表导出（`to_html` / wasm `html`；parity 254 项）（ADR 0103）。
- M98 已落地：`top_n` 变换（按分区和字段取前 N 行；parity 256 项）（ADR 0104）。
- M99 已落地：`log` 变换（正数值字段的自然对数；parity 258 项）（ADR 0105）。
- M100 已落地：`exp` 变换（有限数值字段的自然指数；parity 260 项）（ADR 0106）。
- M101 已落地：wasm 事件在释放上下文借用后派发（宿主回调可同步查询 `tooltip`/`legend_layout`），fluxen 的 FoF Addon 渲染悬浮提示与可点击图例（ADR 0107）。
- M102 已落地：连续颜色图例数据（`Controls` 上的 `ColorLegend`、wasm `color_legend`）与 fluxen 渐变图例浮层（ADR 0108）。
- M103 已落地：`quantile` 聚合/窗口算子（可选 `q`、线性插值；parity 264 项）（ADR 0109）。

示例在 [examples/](examples/)，固定布局的 acc 画廊在 [examples/gallery/](examples/gallery/)；crate 在 `crates/fof`。
