// The round screen: a green picture of the way ahead, drawn from three numbers.
Shader "Space Trucking/Tube"
{
    Properties
    {
        _Lit ("Phosphor", Color) = (0.42, 1, 0.45, 1)
        _Dark ("Unlit", Color) = (0.010, 0.045, 0.020, 1)
        _Power ("Brightness", Range(0, 4)) = 1.4
        _Flown ("How far flown", Range(0, 1)) = 0
        _Speed ("Under way", Range(0, 1)) = 0
    }
    SubShader
    {
        Tags { "RenderType" = "Opaque" }
        Pass
        {
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma target 3.0
            #pragma multi_compile_instancing
            #include "UnityCG.cginc"
            half4 _Lit, _Dark;
            float _Power, _Flown, _Speed;
            uniform half _UdonShipDim;

            struct appdata { float4 vertex : POSITION; float2 uv : TEXCOORD0; UNITY_VERTEX_INPUT_INSTANCE_ID };
            struct v2f { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; UNITY_VERTEX_OUTPUT_STEREO };

            v2f vert(appdata v)
            {
                v2f o;
                UNITY_SETUP_INSTANCE_ID(v);
                UNITY_INITIALIZE_OUTPUT(v2f, o);
                UNITY_INITIALIZE_VERTEX_OUTPUT_STEREO(o);
                o.pos = UnityObjectToClipPos(v.vertex);
                o.uv = v.uv;
                return o;
            }

            float hash(float2 p) { return frac(sin(dot(p, float2(41.3, 289.1))) * 43758.5); }
            float ring(float r, float at, float wide) { return smoothstep(wide, 0, abs(r - at)); }

            half4 frag(v2f i) : SV_Target
            {
                const float cells = 96;
                float2 q = (floor(i.uv * cells) + 0.5) / cells * 2 - 1; // hard pixels here too
                float r = length(q), a = atan2(q.x, q.y);
                float on = ring(r, 0.33, 0.02) * 0.28 + ring(r, 0.64, 0.02) * 0.28 + ring(r, 0.93, 0.02) * 0.4;
                on += (smoothstep(0.014, 0, abs(q.x)) + smoothstep(0.014, 0, abs(q.y))) * 0.16 * step(r, 0.93);

                // A slow arm, and what it last touched fading behind it.
                float arm = frac(_Time.y / 9.0);
                float behind = frac(arm - (a / 6.2831853 + 0.5));
                on += pow(1 - behind, 7) * 0.55 * step(r, 0.93);

                // Specks drift down past us while we are under way.
                float2 lane = float2(floor((q.x + 1) * 9), 0);
                float drop = frac(hash(lane) + _Time.y * (0.02 + 0.10 * _Speed) * (0.6 + hash(lane + 3)));
                float2 speck = float2((lane.x + 0.5 + (hash(lane + 7) - 0.5) * 0.7) / 9 - 1, 1 - 2 * drop);
                on += step(length(q - speck), 0.022) * step(r, 0.90) * (0.25 + 0.75 * pow(1 - behind, 2));

                // Where we are going grows as we get there.
                float2 port = float2(0.20, 0.70 - 0.62 * _Flown);
                float big = lerp(0.05, 0.20, _Flown * _Flown);
                on += step(length(q - port), big) * (0.45 + 0.35 * step(0, sin((q.y - port.y) * 60)));
                // Us: a small arrowhead at the bottom.
                float2 us = q - float2(0, -0.52);
                on += step(abs(us.x), 0.07 - us.y * 0.5) * step(-0.06, us.y) * step(us.y, 0.13) * 0.95;

                float line_ = 0.82 + 0.18 * step(0.5, frac(i.uv.y * cells * 0.5));
                float flick = 0.96 + 0.04 * hash(floor(_Time.yy * 13));
                float edge = smoothstep(1.02, 0.80, r);
                float3 c = _Dark.rgb + _Lit.rgb * saturate(on) * line_ * flick * _Power;
                return half4(c * edge * (1 - _UdonShipDim * 0.5), 1);
            }
            ENDCG
        }
    }
}
