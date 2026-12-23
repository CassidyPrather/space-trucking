// Every solid surface in the game. The pictures are small and their pixels are hard,
// but the edges of the pixels are filtered, so nothing crawls in a headset.
//
// Vertex colour: RGB multiplies the surface, alpha is how worn that corner is.
// Mask picture: R metal, G how much wear reaches this pixel, B glow, A smoothness.
// Rooms carry their light in a picture (BAKED). Whatever moves takes it from probes.
Shader "Space Trucking/Worn"
{
    Properties
    {
        _MainTex ("Colour", 2D) = "white" {}
        _MaskTex ("Metal, wear, glow, smoothness", 2D) = "black" {}
        [Normal] _BumpMap ("Normal", 2D) = "bump" {}
        _BumpScale ("Bump", Range(0, 2)) = 0.8
        _WornColor ("Worn: colour", Color) = (0.6, 0.6, 0.6, 1)
        _WornMetal ("Worn: metal", Range(0, 1)) = 1
        _WornSmooth ("Worn: smoothness", Range(0, 1)) = 0.6
        _Glow ("Glow", Range(0, 8)) = 0
        [Toggle(BAKED)] _HasBake ("Light is in a picture", Float) = 0
        [NoScaleOffset] _Baked ("Light", 2D) = "white" {}
        _BakedGain ("Light: strength", Range(0, 4)) = 1
        [Header(Lamps that metal and varnish catch. Position then reach)]
        _Lamp0 ("Lamp 1", Vector) = (0, 0, 0, 0)
        [HDR] _LampTint0 ("Lamp 1: colour", Color) = (0, 0, 0, 1)
        _Lamp1 ("Lamp 2", Vector) = (0, 0, 0, 0)
        [HDR] _LampTint1 ("Lamp 2: colour", Color) = (0, 0, 0, 1)
        _Lamp2 ("Lamp 3", Vector) = (0, 0, 0, 0)
        [HDR] _LampTint2 ("Lamp 3: colour", Color) = (0, 0, 0, 1)
        _Lamp3 ("Lamp 4", Vector) = (0, 0, 0, 0)
        [HDR] _LampTint3 ("Lamp 4: colour", Color) = (0, 0, 0, 1)
    }
    SubShader
    {
        Tags { "RenderType" = "Opaque" "Queue" = "Geometry" }

        CGPROGRAM
        #pragma surface surf Worn noshadow nolightmap nodynlightmap nodirlightmap nometa
        #pragma target 3.5
        #pragma shader_feature_local BAKED
        #include "UnityPBSLighting.cginc"

        sampler2D _MainTex, _MaskTex, _BumpMap, _Baked;
        float4 _MainTex_TexelSize;
        half _BumpScale, _WornMetal, _WornSmooth, _Glow, _BakedGain;
        half4 _WornColor;
        float4 _Lamp0, _Lamp1, _Lamp2, _Lamp3;
        half4 _LampTint0, _LampTint1, _LampTint2, _LampTint3;
        // Set by the game: 0 as baked, 1 lights out. A jolt makes it stutter.
        uniform half _UdonShipDim;

        struct Input
        {
            float2 uv_MainTex;
            float2 uv2_Baked;
            float4 color : COLOR;
            float3 worldPos;
            float3 worldNormal;
            INTERNAL_DATA
        };

        // There are no real lights in the game, so the glint of a lamp on brass is worked
        // out here. It moves as you do, which is most of what makes metal look like metal.
        half3 Glint(float4 lamp, half3 tint, float3 at, half3 normal, half3 eye, half rough, half3 f0)
        {
            float3 way = lamp.xyz - at;
            float far2 = dot(way, way);
            half fade = saturate(1 - far2 / max(1e-3, lamp.w * lamp.w));
            way *= rsqrt(max(far2, 1e-4));
            half3 mid = normalize(way + eye);
            half nl = saturate(dot(normal, way)), nh = saturate(dot(normal, mid)), lh = saturate(dot(way, mid));
            half a2 = rough * rough;
            half d = nh * nh * (a2 - 1) + 1.0001;
            half shine = a2 / (max(0.1, lh * lh) * (rough + 0.5) * d * d * 4);
            return tint * f0 * (min(shine, 9) * nl * fade * fade / (0.6 + far2));
        }

        // Hard pixels with edges one screen pixel wide.
        float2 Crisp(float2 uv)
        {
            float2 p = uv * _MainTex_TexelSize.zw;
            float2 seam = floor(p + 0.5);
            float2 wide = max(fwidth(p), 1e-4);
            return (seam + clamp((p - seam) / wide, -0.5, 0.5)) * _MainTex_TexelSize.xy;
        }

        half4 LightingWorn(SurfaceOutputStandard s, half3 viewDir, UnityGI gi)
        {
            return LightingStandard(s, viewDir, gi);
        }

        void LightingWorn_GI(SurfaceOutputStandard s, UnityGIInput data, inout UnityGI gi)
        {
            LightingStandard_GI(s, data, gi);
            #ifdef BAKED
            gi.indirect.diffuse = 0; // already in the picture
            #else
            gi.indirect.diffuse *= 1 - _UdonShipDim * 0.85;
            #endif
            gi.indirect.specular *= 1 - _UdonShipDim * 0.85;
        }

        void surf(Input IN, inout SurfaceOutputStandard o)
        {
            float2 uv = Crisp(IN.uv_MainTex);
            float2 dx = ddx(IN.uv_MainTex), dy = ddy(IN.uv_MainTex);
            half4 mask = tex2Dgrad(_MaskTex, uv, dx, dy);
            half worn = step(mask.g, IN.color.a - 0.001);
            half3 colour = lerp(tex2Dgrad(_MainTex, uv, dx, dy).rgb, _WornColor.rgb, worn) * IN.color.rgb;
            o.Metallic = lerp(mask.r, _WornMetal, worn);
            o.Smoothness = lerp(mask.a, _WornSmooth, worn);
            o.Normal = UnpackScaleNormal(tex2Dgrad(_BumpMap, uv, dx, dy), _BumpScale * (1 - worn));
            o.Albedo = colour;
            o.Emission = colour * (mask.b * _Glow);
            half lit = 1;
            #ifdef BAKED
            half3 light = tex2D(_Baked, IN.uv2_Baked).rgb * (_BakedGain * (1 - _UdonShipDim * 0.85));
            // Metal keeps a little of its own colour, or it would only be as good as its reflections.
            o.Emission += colour * light * (1 - o.Metallic * 0.72);
            lit = saturate(dot(light, half3(0.4, 0.4, 0.2)) * 2.4 + 0.04);
            #else
            lit = saturate(dot(IN.color.rgb, 0.4) + 0.1);
            #endif
            o.Occlusion = lit;

            half3 normal = normalize(WorldNormalVector(IN, o.Normal));
            half3 eye = normalize(_WorldSpaceCameraPos - IN.worldPos);
            // Small bumps far away would sparkle: let them go dull instead.
            half shake = dot(fwidth(normal), fwidth(normal));
            half rough = sqrt(saturate(pow(1 - o.Smoothness, 4) + 0.0025 + min(shake * 0.5, 0.2)));
            half3 f0 = lerp(0.04, colour, o.Metallic);
            o.Emission += (Glint(_Lamp0, _LampTint0.rgb, IN.worldPos, normal, eye, rough, f0)
                + Glint(_Lamp1, _LampTint1.rgb, IN.worldPos, normal, eye, rough, f0)
                + Glint(_Lamp2, _LampTint2.rgb, IN.worldPos, normal, eye, rough, f0)
                + Glint(_Lamp3, _LampTint3.rgb, IN.worldPos, normal, eye, rough, f0)) * (lit * (1 - _UdonShipDim));
        }
        ENDCG
    }
    FallBack "Diffuse"
}
