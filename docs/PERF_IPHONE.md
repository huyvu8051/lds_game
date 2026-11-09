# Phone performance

What was done to the renderer for the phone, what it measured out at, and what
is left. The phone is the constraint that matters: it is fragment-bound at
120 Hz and it gets hot, so every item here is weighed in milliseconds of
fragment time or in bytes read per vertex, not in draw calls.

Test conditions, because they change the answer: **100% resolution** and
**120 Hz**. At 100% there is one command buffer for the scene, which is what
makes the encoder breakdown below readable. Anything measured at a lower
resolution scale is measuring a different renderer.

`RESOLUTION_SCALE_DEFAULT` is 1.0 (`crates/client/src/graphics_settings.rs`)
so the default matches how the game is actually judged. `MENU_FPS_CAP` is 30
(`crates/client/src/cadisplaylink/native_menu.rs`) — the menu has no reason to
run at 120.

## What the phone actually spends

Measured again after the two fixes below, same viewpoint, HUD off:

| | before | after |
|---|---|---|
| scene pass | 3.281 | 3.323 |
| sun shadow | 0.427 | 0.463 |
| point shadow | 0.551 | gone |
| system compositor | 4.101 | 2.132 |
| **fragment total** | **8.361** | **5.920** |

The 120 Hz budget is 8.333 ms, so the frame went from 100.3% of it to 71.0%.
The app now submits exactly two render command buffers a frame, both at
1.00/frame: the sun shadow and the scene. Two findings got it there.

### The point shadow pass ran for a light that does not exist

`FALLBACK_LIGHT.range` is 4000. `LightUniform::from_snapshots` substitutes
that fallback whenever the snapshot carries no point light -- which is the
normal state, because the only `PointLight` in the game is the muzzle flash
(0.05 s lifetime) and `desert_city` has none of its own. So the pass's guard,
`light.range > 0.0`, was true on every frame, and the pass built a 90 degree
frustum 4000 units deep from [400, 800, 400], kept essentially the whole map
through frustum culling, and drew it into a 2048 square depth map.

The muzzle flash itself declares `shadow_maps_enabled: false`. The renderer
ignored it -- the flag was not even in `LightSnapshot`.

Cost: 0.892 ms/frame of GPU time, 0.551 of it fragment. The pass is now gated
on a real, shadow-casting, visible point light, so it runs while the trigger
is held and not otherwise.

Two things that had to come with it. The shader samples the point shadow map
whenever `atten > 0`, and with the fallback's range of 4000 that is nearly
every fragment in the map -- so skipping the pass without more would leave it
reading the last frame that did run. The map is now cleared to depth 1.0 once
per transition out of casting, which `LessEqual` compare reads back as lit.
And the far plane was `light.range.max(SHADOW_DISTANCE * 2.0)`, never below 80
for a muzzle flash that lights 3.2 units; it is now the light's own range.

### The Metal layer was not opaque

`MetalView.swift` set `backgroundColor` to clear and never said the layer was
opaque, so the compositor had to blend the full drawable against what was
behind it rather than copy it. In the trace that was a per-frame
`Read Surface: 404 -> Write Surface: 401/402/403` costing 1.319 ms/frame,
plus 1.037 ms/frame of compositor compute.

With `isOpaque` set on the view and `set_opaque(true)` on the layer in the
renderer, those became a plain `Write Surface` at 0.398 ms/frame and the
compute dropped to 0.476. Compositor fragment time fell 4.101 -> 2.132.

Nothing renders wrong: the scene pass clears to alpha 1 across the whole
drawable, so there was never anything behind the layer to show through.

iPhone 14 Pro Max, Metal System Trace, 21 s at a viewpoint chosen because it
visibly drops frames. Fragment time per frame, HUD off:

| encoder | ms/frame |
|---|---|
| scene (`Command Buffer 2:Render Command 0`) | 3.281 |
| system compositor (five surface blits) | 4.099 |
| `Command Buffer 1` / `Command Buffer 0` | 0.978 |
| **total** | **8.358** |

The 120 Hz budget is 8.333 ms. Fragment is at 100.3% of it — the frame is
fragment-bound, and it is bound with **half the cost outside the scene pass**.
The compositor blits are iOS composing our layer, not our shaders.

The lesson that keeps mattering: optimising the scene pass alone cannot get
this frame under budget, because the scene pass is only 39% of the fragment
time. Layer count and layer size are the other lever.

GPU occupancy over the same trace, same viewpoint:

| | Fragment | Vertex |
|---|---|---|
| app | 47.9% | 30.6% |
| system | 38.3% | 16.2% |

With the Metal HUD **on**, app Fragment goes to 74.5% and app Vertex to 41.0%,
and the app's fragment interval count doubles (7516 → 14741). The HUD is for
counting encoders, never for timing. `docs/METAL_HUD.md` says the same thing.

Vertex load tracks open sightlines: it is highest exactly where the map is
long and wide, which is the shape of a renderer with no occlusion beyond the
tiler's own Hidden Surface Removal.

**The view-angle lag predates this work.** It was bisected back past the first
of these commits and reproduces on the parent of the whole series, so none of
the changes below caused it. It is still unexplained.

## What was changed

In `metal_renderer` (branch `perf/macos-rigs`):

| commit | what |
|---|---|
| `fe62cbc` | keep the draw list between frames instead of rebuilding it |
| `947c7f3` | count references per asset instead of sweeping on a despawn |
| `fb8cba7` | keep an index of the transparent slots |
| `e94da36` | delete the optic pass |
| `8b7e1fe` | cut per-draw encoding, per-pixel work and geometry bandwidth |
| `63c5c3f` | switches for the parts of the opaque pass that scale with the view |
| `f41235a` | keep the tangent out of the interpolants that have no use for it |

The one with the most in it is `8b7e1fe`. Three separate things:

- **Vertex 56 → 40 bytes.** Normal and tangent became `snorm16` pairs, uv2
  became `unorm16`. Verified both sides agree on the layout
  (`size=40 normal@12 uv@20 tangent@28 uv2@36` in Rust and in MSL) and that
  the worst-case normal error is 0.00149°. Note `struct Vertex` is declared
  **twice** — the shadow shader reads the same buffer — so a change to one
  without the other is a silent stride mismatch.
- **Pass/mesh uniform split**, so the per-draw `setVertexBytes` carries only
  what varies per draw and stays under the 4 KB limit.
- **Incremental opaque ordering.** The first version rebuilt the order on
  every mesh update and cost 126 µs/frame during combat, which was worse than
  what it replaced. It now appends and `swap_remove`s, regrouping only once 64
  are pending.

In this repo, `f94f361` made the `Alpha` material in `desert_city` opaque —
it never had anything but opaque texels. Blended primitives went 217 → 18.
Blending is fragment work that the tiler cannot discard, so this is the
cheapest fragment win in the series.

### Switches for A/B on device

`63c5c3f` added three env toggles so each view-scaling part of the opaque pass
can be turned off on the phone without a rebuild:

```
NO_FLAT_NORMAL_PIPELINE   NO_TEXTURE_BIND_GUARD   NO_OPAQUE_SORT
```

These exist because the whole series was once sitting uncommitted as 151 hunks
in one file, which made a bisect impossible. Commit the perf work in pieces.

## What is left, in the order the measurements put it

The honest headline first: **at this viewpoint the frame is not bound by
anything in this app.** 118 fps, fragment 5.920 ms against an 8.333 ms budget,
GPU at its minimum performance state, CPU at about 0.65 of a core, and the main
thread blocked 72.6% of the time inside `nextDrawable`. The app asks for a
drawable and waits for the display. That is what a frame loop should look like.

So nothing below is a bottleneck fix. They are reductions in how much work is
done per frame, which is a battery and thermal argument, not a frame-rate one.

**1. Measure a hot phone.** Every trace here was recorded with a thermoelectric
cooler attached, so the thermal state never leaves Nominal and there is no
thermal behaviour in the data at all. That was the right call for finding a
bottleneck and the wrong data for answering "why does it get hot". Record
without the cooler, long enough to leave Nominal, with `Power Profiler`
alongside, and watch what changes at each thermal transition. Until that
exists, any ranking of heat causes -- including this one -- is inference.

**2. Cut the draw count** -- merge meshes by material and spatial cluster.
`AGX::*` plus `*ResourceListAddHashValue` is over 15% of sampled cycles, the
largest single thing in the app's CPU profile. It is 15% of 0.65 of a core, so
expect a modest power win rather than a visible one.

**3. Move fragment math to F16.** The GPU is ALU-bound (limiter 60%, max 99%)
and does that arithmetic in F32 -- F16 utilization is 0.62%. The clearest
headroom on the GPU side, though the GPU never leaves its minimum clock here.

**Re-encode the gore textures** -- *demoted*. They do carry exactly one mip
level, so distant samples fetch at full resolution, and this document used to
call that the largest remaining fragment cost. The counters disagree: Texture
Cache Limiter is 8.89% and read bandwidth 2.38 against a 28.0 peak. Worth
fixing as asset hygiene, not as a performance measure.

**Split the skinned uniforms** the way the static ones were split in `8b7e1fe`.
Measured as marginal at 10 zombies; revisit if the zombie count goes up.

### Unmeasured: what the lighting work changed

Everything above was measured before the renderer learned to light properly.
None of what follows has been on the phone, and by this document's own rule
that makes all of it inference. It is recorded so the next trace knows what
to look for, and every item has a switch so it can be measured by difference.

Taken away:

- **The map stopped casting into the shadow map.** It was off by default
  already, so this removed the code rather than the work -- but the sun pass
  now draws characters only, where the 0.463 ms above was the whole scene.
  Whatever that pass costs now, it is not that number.

Added, all of it per fragment:

| | where | switch |
|---|---|---|
| linear light: one multiply in, one `sqrt` out | every scene fragment | `NO_LINEAR_LIGHT=1` |
| a procedural bump: three noise fetches, two screen-space derivatives | only meshes with no normal map, which on desert_city is most of them | `NO_DETAIL_NORMAL=1` |
| roughness into shininess, metallic into the specular tint | every scene fragment | none |
| indirect light as a colour | replaces a scalar; same fetch, wider | none |
| a second blended pipeline, with normal mapping | blended meshes that bind a map, which is blood and nothing else | none |

The detail normal is the one to watch. It rides the flat-normal pipelines,
which were written to make untextured meshes *cheaper*, and it has turned
them into the expensive ones -- on a map where four materials with no normal
map cover 84% of the triangles.

## Where the heat comes from

Measured with a thermoelectric cooler on the phone, so nothing here is a
throttled number: `device-thermal-state-intervals` reads **Nominal** for the
whole run. This is un-throttled steady demand.

**The GPU is not what ramps power.** `gpu-performance-state-intervals` says the
A16 GPU sat at its **Minimum** performance state for 100% of the run -- and
100% before the fixes too (17.41 s of 17.41 s in the pre-fix trace). The GPU
never clocks up for this workload, so its contribution to heat is not a clock
ramp. Read the GPU counters in that light: ALU Limiter at 60% is 60% of the
*minimum-clock* GPU.

**The CPU is not saturated either.** An earlier version of this section claimed
both performance cores ran continuously, from a sampled table that reported
Main Thread as 100% Running. That was wrong: `kdebug-counters-with-time-sample`
samples predominantly while a thread is on-CPU, so reading residency off it is
circular. The `thread-state` schema carries real intervals, and its per-thread
totals sum to the trace length, which is the check that it means what it says:

| thread | Blocked | Running | Runnable |
|---|---|---|---|
| Main Thread | 72.6% | 23.7% | 3.5% |
| Compute Task Pool (two threads) | 69.4% | 20.5% | 4.6% |
| Async Compute Task Pool | 99.8% | 0.1% | — |

That is 2.58 s + 4.46 s = 7.04 s of CPU across 10.87 s of wall clock: about
**0.65 of one core**, not two cores pegged. It agrees with
`ca-client-buffer-wait-interval`, which records one wait per frame averaging
**4.679 ms** against an 8.47 ms frame -- the main thread spends most of a frame
blocked in `nextDrawable`, waiting for the display.

Where the app's CPU work does run is still worth knowing: 98.3% of
`CPU Profiler` samples land on the two P cores (CPU 4 53.5%, CPU 5 44.7%) and
1.7% on the four E cores. That is placement, not utilization.

The largest identifiable slice of that work is **Metal's own draw encoding**,
not game logic. By leaf symbol, as a share of sampled cycles:

| share | symbol |
|---|---|
| 6.8% | `AGX::RenderContext::encodeISPPrimitiveType` |
| 2.9% | `AGX::RenderUSCStateLoader::extractProgramVariant` |
| 2.1% | `NativeMetalRenderer::render_frame` |
| 1.8% | `AGX::ESLStateLoadEncoderGen1::emitUscState` |
| 1.6% | `bevy_ecs QueryParIter::for_each_init` |
| 1.6% | `NativeMetalRenderer::draw_scene` |
| 1.4% / 1.1% | `ioGPUResourceListAddHashValue` / `MTLResourceListAddHashValue` |
| 3.6% / 1.0% | `avian3d propagate_collider_transforms_recursive` / `parry3d TriMesh::aabb` |

The `AGX::*` and `*ResourceListAddHashValue` frames together are over 15% of
sampled cycles -- the CPU price of issuing draws, and the biggest single thing
in the app's CPU profile. But it is 15% of 0.65 of a core, so it is a frame-time
and battery argument, not the explanation for a hot phone.

**What these traces do not answer.** They were recorded with a thermoelectric
cooler on the phone, which is right for finding a bottleneck -- nothing is
throttled -- but it also means `device-thermal-state-intervals` reads Nominal
throughout and there is no thermal behaviour in them to study. Nothing measured
here is a device under thermal stress. Answering "why does it get hot" needs a
run **without** the cooler, long enough to leave Nominal, watching the thermal
state transitions and the `Power Profiler` template alongside them.

### The GPU counters, and what they rule out

From `Metal GPU Counters` (means over 15 s; every percentage counter declares a
range of 100, and the observed maxima stay under it):

| counter | mean | max |
|---|---|---|
| ALU Limiter | 60.12% | 99.25% |
| Fragment Occupancy | 56.55% | 94.04% |
| ALU Utilization | 50.28% | 82.12% |
| F32 Utilization | 38.94% | 62.32% |
| Texture Filtering Limiter | 34.32% | 66.54% |
| Texture Sample Limiter | 33.44% | 65.84% |
| GPU Last Level Cache Limiter | 12.46% | 54.55% |
| Texture Cache Limiter | 8.89% | 21.79% |
| GPU Read / Write Bandwidth | 2.38 / 1.85 | 28.0 / 15.4 |
| F16 Utilization | 0.62% | 21.03% |
| Partial Renders Count | 0 | 0 |

The GPU is **ALU-bound**, and it does that arithmetic almost entirely in F32 --
F16 utilization is 0.62%. Half precision where the shader can take it is the
lever on the GPU side.

What this **rules out**: memory traffic. Texture Cache Limiter is 8.89% and
last-level cache 12.46%, read bandwidth 2.38 against a 28.0 peak. The earlier
guess in this document -- that the single-mip gore textures were the largest
remaining fragment cost -- is not what the counters say. Texture *filtering*
(34%) outranks texture *cache* (8.9%), so the sampler's work costs more than
its misses. `Partial Renders Count` of 0 also means nothing is spilling tile
memory.

### What could not be measured from the terminal

- **Per-line shader costs.** `gpu-shader-profiler-sample` exports, but each
  sample is a bare shader-core PC with no process id, and the shader address
  ranges collide: 121 range pairs overlap between this app and other
  processes, and the game's `ui_fragment` scored the exact share the system's
  `tile_simd_blur_5` did in an unfiltered pass. Attribution by address range is
  therefore not trustworthy. The real path is the `.gputrace` in Xcode.
- **Getting that `.gputrace` off the device.** `MetalCaptureEnabled` is now in
  `Info.plist`, so `GFX_CAPTURE=<n>` works and writes the bundle -- but
  `devicectl device copy from` fails on it with POSIX 62 (ELOOP): the bundle
  holds symlinks and devicectl opens with `O_NOFOLLOW`. Use Xcode's Devices and
  Simulators window, Download Container, instead.
- **L1D cache misses.** The `CPU Counters` instrument does advertise an
  `l1d_miss_sampling` counting mode on this device. But recording the stock
  template through `xctrace` leaves the counter columns as `<sentinel/>` --
  no PMU events get configured. Configuring events appears to need the
  Instruments GUI once, saved as a custom template that `xctrace --template`
  can then take by path.

## How it ended

The phone does not get hot any more. Walking laps of the map produces nothing;
switching the autopilot on and letting it fight warms the phone only after a
while. That is the owner's hands, over a session, on the final build -- not a
measurement, and this document should not pretend otherwise. It is also the
only thermal evidence that exists here, because every trace was recorded with a
thermoelectric cooler attached and so reads `Nominal` from end to end.

**Which change did it is not known.** Nobody was watching the thermal state
when it turned, so there is no before-and-after to point at. Four candidates,
with what each is worth by measurement:

| | measured |
|---|---|
| the layer became opaque | compositor fragment 4.101 -> 2.132 ms a frame |
| the point shadow pass went | 0.551 ms fragment, 0.341 vertex, every frame |
| the schedules went single-threaded | `update` 3.02 -> 2.65 ms on the phone |
| the effects are off in the shipped defaults | blood spray, blood stains, screen effects and fog are all `false` in `default_settings_mobile.ron` |

The first two are the larger by far: together about 2.5 ms of GPU fragment time
a frame, which at 117 fps is roughly 290 ms of GPU work removed from every
second. The executor is 0.37 ms of CPU. The fourth is not a change at all --
those effects were already off -- but it belongs on the list, because the
observation was made with them off and would not transfer to a build that turns
them on.

Saying more than that would be inventing a cause for an effect nobody measured.
What would settle it is one run on each side of a fix with no cooler attached,
long enough to leave `Nominal`, which is the measurement this document has
wanted from the beginning and still does not have.

## Measuring again

**A reinstall wipes the app's persisted graphics settings.** Two traces were
lost to this: the Metal HUD came back on by itself, and shadow quality came
back as 0 -- which skips both shadow passes, so a trace recorded in that state
cannot say anything about either of them. Check `[config] shadow map Npx
(quality N)` in the app's own log before trusting a shadow measurement.

**The HUD costs more than whatever is being measured and moves between runs.**
It was 3.701 ms/frame of fragment in one trace and 5.089 in the next, because
a different set of elements was enabled. It also inserts its own command
buffers, which renumbers everyone else's -- so per-buffer attribution stops
being trustworthy with the HUD on. Record with it off, or compare only
HUD-on against HUD-on.

**Launching from the home screen does not pick up `MTL_HUD_ENABLED=0`** --
only a `devicectl ... --environment-variables` launch does, and that restarts
the app, which loses wherever the camera was.

Use `profile.sh` from `desert_swift_metal` — it records an Instruments trace
and reads nothing off the screen. Two things that cost a trace each:

- It needs `PROC_NAME=bevy_in_iOS`.
- `devicectl --console` plus a `kill` sends SIGTERM to the app and destroys
  the recording. Stop it the way the script does.

Run with `MAP_ID=1`; without it the build sits in the menu, which is capped at
30 and measures nothing.

---

## Tách "đi quanh map" khỏi "giao tranh"

Autopilot làm mọi thứ cùng lúc — chọn mục tiêu, bắn tia line-of-sight mỗi
tick, nghiêng người, né, ngắm, bắn. Bật nó lên rồi thấy máy nóng chỉ nói được
rằng *một thứ gì đó* trong đó tốn nhiệt. Patrol đi đúng ngần ấy đường, qua
đúng navmesh đó, và không làm phần còn lại.

| | |
|---|---|
| `PATROL=1` | đi theo tuyến, không bắn |
| `PATROL=1 PATROL_FIRE=1` | đi, và bắn thứ nó đi ngang qua |
| nút `Patrol` / `Patrol Fire` | cùng hai thứ đó, trong settings menu — dùng khi cầm máy, vì env var chỉ tới được qua `devicectl` |

Patrol và autopilot **không bao giờ lái cùng lúc**: bật cái này tắt cái kia.
Cả hai ghi chung `AutopilotIntent`, nên chạy song song thì không đo được cái
nào.

Ba con số để so, lấy từ `NATIVE_STATS=1`: đứng yên → patrol → patrol có bắn →
autopilot. Hiệu giữa nấc 2 và 3 là cái giá của việc bắn; giữa 3 và 4 là cái
giá của phần nghĩ trong autopilot.

### Tuyến đường

`crates/client/assets/maps/<map>/patrol_points.ron`, cùng định dạng và cùng
editor với `zombie_spawns.ron` bên cạnh. Map không có file riêng thì dùng luôn
các điểm spawn zombie.

desert_city có 10 điểm, lấy từ chính 12 điểm spawn zombie, bỏ 2 trong 3 điểm
chụm vào nhau ở đầu bắc. Lấy từ đó chứ không tự bịa toạ độ, vì waypoint chỉ có
đúng một yêu cầu — phải có thứ gì đó đi tới được nó — mà các điểm spawn đã
mang sẵn tính chất đó.

### Ba thứ đã cắn vào rig này, đã sửa

- **Player bị zombie ăn.** Patrol không bắn nên bị ăn thịt, mà player chết thì
  `send_player_input` thoát sớm — nhìn từ ngoài **giống hệt lỗi tìm đường**.
  Mất một vòng debug mới nhận ra, và chỉ lộ khi chạy với `ZOMBIE_COUNT=0`.
  Giờ patrol bật bất tử trong lúc đi, và trả lại đúng trạng thái cũ khi tắt.
- **"Tới nơi" chỉ đo theo mặt bằng**, nên patrol tuyên bố tới waypoint trong
  khi đứng ở tầng thấp hơn 2 m, rồi kẹt luôn dưới đó. Giờ đòi cả độ cao.
- **Bỏ waypoint giữa đường.** Đi vòng quanh toà nhà làm khoảng cách đường chim
  bay *tăng* một lúc, mà ngưỡng 6 giây coi đó là thất bại. Nâng lên 12.

Còn lại: một ổ kẹt quanh `52, 24` trên desert_city mà patrol rơi xuống tầng
dưới. Cơ chế cứu (đứng im 20 giây thì nhấc lên waypoint) gỡ được, và **in ra
mỗi lần** — một lần chạy toàn teleport không bao giờ bị nhầm là một lần chạy
đi bộ.

---

## FREEZE_ZOMBIES giờ tắt luôn phần nghĩ

Desktop, desert_city, `NO_AUTOPILOT=1`, player đứng yên, xen kẽ 2 lượt, bỏ 6
giây đầu, trung vị `update`:

| | cột 1 | cột 2 |
|---|---|---|
| A — zombie đi bình thường | 3.60 ms | 3.67 ms |
| B — `FREEZE_ZOMBIES=1` | 3.46 | 3.48 |
| C — `ABLATE` bỏ hẳn `zombie_ai` | 3.38 | 3.35 |
| **toàn bộ zombie AI** (A−C) | **+0.23** | **+0.31** |
| freeze gỡ được (A−B) | +0.14 | +0.19 |
| **còn lại sau freeze** (B−C) | **+0.09** | **+0.13** |

> **Hai cột này lẽ ra là 20 và 40 zombie, và chúng không phải.**
> `spawn_initial_zombies` chặn ở số điểm spawn được author, tức **12** trên
> desert_city, nên `ZOMBIE_COUNT=20` và `=40` cho ra **cùng một bầy**. Hai cột
> là hai lần chạy của cùng một cấu hình.
>
> Nên kết luận "gấp đôi bầy chỉ thêm 0.08 ms" đã bị **rút lại**: 0.08 ms đó là
> nhiễu giữa hai lần chạy giống hệt nhau — một con số hữu ích theo nghĩa khác,
> nó là sàn nhiễu của rig này. **Chi phí AI theo số zombie vẫn chưa đo được.**
>
> Giờ lúc spawn có in ra khi bị chặn, để cái bẫy này không lừa được lần nữa.

Các hiệu số *trong cùng một cột* thì vẫn đứng vững: A, B, C ở đó chạy cùng một
bầy, hai lượt mỗi ô khớp nhau trong 0.05 ms.

**Trước đây freeze chỉ chặn `move_zombies`.** Nó `return` sớm, nên không ghi
`AgentTarget3d` nữa — nhưng `near_player_scorer`, `chase_action_system` và
`Thinker` của big-brain nằm ở `FixedPreUpdate` và **vẫn chạy mọi tick**.
Khoảng 40% chi phí AI sống sót qua freeze.

Giờ ba set của big-brain — `Scorers`, `Thinkers`, `Actions` — đều gate theo cờ
freeze, và `move_zombies` ru ngủ cả bầy **một lần** thay vì quét lại 64 lần
mỗi giây. Đo lại, 40 zombie, 3 lượt:

| | trước | sau |
|---|---|---|
| toàn bộ zombie AI (A−C) | +0.31 ms | +0.29 ms |
| freeze gỡ được (A−B) | +0.19 | **+0.23** |
| **còn sót** (B−C) | +0.13 | **+0.06** |

Phần sót giảm còn một nửa, và quan trọng hơn: ba lượt của B giờ ra
3.23/3.24/3.23 — đường chạy khi đóng băng đã thật sự đứng yên. 0.06 ms còn lại
là phần đồng bộ agent của landmass ở 64 Hz cộng `tick_respawns`, không phải
tính đường.

Riêng việc ru ngủ một lần **không đo được lợi ích** ở 40 zombie; giữ lại vì nó
biến đường chạy khi freeze từ O(số zombie) mỗi tick thành O(1), và số zombie
trên máy có thể cao hơn.

**Tìm đường gần như không phải thủ phạm gây nóng.** Gấp đôi zombie từ 20 lên
40 chỉ thêm 0.08 ms — vì `LandmassSystems::Update` đã bị ghìm xuống 10 Hz
trong `FixedUpdate` từ trước (xem `navigation.rs`). Toàn bộ zombie AI là 6–8%
của `update`, mà `update` chỉ là một phần của frame.

### Một giả thuyết đã bị chính số liệu bác

Tôi đoán zombie bị freeze **giữa chừng** sẽ giữ nguyên `AgentTarget3d` cũ và
landmass cứ thế lái tiếp. Cơ chế thì đúng, nhưng độ lớn thì không: thêm
`FREEZE_AFTER=12` để freeze một cảnh đang chạy, 40 zombie, giữ target so với
xoá target ra **cùng một con số trong phạm vi nhiễu** (−0.07 ms, trong khi hai
lượt của một cấu hình đã lệch nhau 0.22 ms).

Vẫn xoá target khi freeze, nhưng vì *đóng băng thì phải là đóng băng*, không
phải vì nó tiết kiệm được gì.

`FREEZE_AFTER=<giây>` giữ lại: freeze một cảnh đang chạy là thứ cái nút trong
menu thật sự làm, khác với freeze từ lúc khởi động.


### Zombie áp sát player thì còn tìm đường không? Có, và giờ thì không nữa.

`move_zombies` ghi `AgentTarget3d::Point(...)` **vô điều kiện**, trước cả chỗ
kiểm tra `ZOMBIE_STOP_DISTANCE`. Nên cả một đám vây quanh player — tức toàn bộ
một trận đánh — vẫn giữ đích và landmass vẫn lái từng con, tới một player cách
một mét, cho một quãng đường không con nào đang đi. Chỗ kiểm tra khoảng cách
bên dưới đã quyết định là chúng đứng yên; nó chỉ không báo cho phần navigation.

Giờ con nào đủ gần để dừng đi thì nhả đích. Có trễ hai ngưỡng chứ không phải
một mốc: con lơ lửng đúng vạch sẽ nhận rồi nhả mỗi tick, còn tốn hơn là cứ giữ.
Nhả ở `ZOMBIE_STOP_DISTANCE`, và chỉ nhận lại khi ra xa gấp rưỡi.

**Đo được gì: không gì cả.** 12 zombie (10 con đang chase, đã đếm để chắc là
chúng thật sự áp sát — 10/10 trong vòng stop distance ở cuối lượt đo), xen kẽ
3 lượt trong cùng một binary: giữ đích 3.45 ms, nhả đích 3.48 ms. Hai dải chồng
lên nhau.

Giữ lại vì **một con không đi thì không nên giữ chỗ cần đến**, và vì khoản tiết
kiệm này tỉ lệ với kích thước đám đông — mà đám đông lớn nhất map này dựng được
qua env là 12, nên nó chưa có cơ hội thể hiện.
