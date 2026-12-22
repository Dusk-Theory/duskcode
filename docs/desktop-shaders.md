# Desktop backgrounds

Open **Settings → Appearance → Atmosphere → Background shader → Edit**.
Choose Aurora, Orbit or Haze to replace the editor draft, or paste your own code.
Select **Preview** after editing. Once the first frame renders, choose **Sky**,
**Chat** or **Terminal** to save that program and activate it on one surface.
**Off** restores the original visuals and keeps the last saved program. Copy
unsaved edits before switching templates. Sky follows the existing sky switch
and appears during work. Chat and Terminal blend at low opacity for legibility.

## WGSL

```wgsl
fn mainImage(uv: vec2f, time: f32) -> vec4f {
    let light = 0.3 + 0.2 * sin(uv.x * 6.28 + time);
    return vec4f(0.55, 0.45, 0.9, light);
}
```

The origin is the top left. UV coordinates range from 0 to 1.
Return RGBA values from 0 to 1. The host supplies three read-only vectors.

| Uniform | x | y | z | w |
| --- | --- | --- | --- | --- |
| data[0] | frame width | frame height | seconds | dark theme flag |
| data[1] | window pointer x, normalized | window pointer y, normalized | working flag | active subagents |
| data[2] | reported tokens per second | context fraction | reserved | reserved |

## GLSL subset

```glsl
void mainImage(out vec4 color, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    color = vec4(uv, 0.7, 0.35 + 0.1 * cos(iTime));
}
```

Use the literal signature prefix `void mainImage`. Pixel coordinates begin at
the bottom left. The host provides `iTime`, `iResolution`, `iMouse` and the
same three data vectors. There are no channels, textures or audio inputs.

## Limits

Only use trusted programs. GPU compilation and rendering can consume substantial
resources. The editor accepts up to 16 KiB, disallows loops, preprocessing and
extra bindings, and validates source with Naga. The host renders a single
offscreen frame at a time, at up to 10, 20 or 30 fps. Reduced motion keeps a
still frame. A supported Metal, Vulkan or DirectX 12 compute adapter is required.
The program and surface choice are local desktop preferences. No model tool can
install a shader through the chat renderer.
