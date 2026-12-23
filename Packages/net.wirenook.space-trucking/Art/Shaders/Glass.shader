// Panes and bottles: mostly what they reflect, a little of what somebody wiped off with a sleeve.
Shader "Space Trucking/Glass"
{
    Properties
    {
        _Tint ("Tint", Color) = (0.75, 0.95, 1, 1)
        _Clear ("How solid, face on", Range(0, 1)) = 0.05
        _Edge ("How solid, edge on", Range(0, 1)) = 0.45
        _Smudge ("Smudges", 2D) = "black" {}
    }
    SubShader
    {
        Tags { "RenderType" = "Transparent" "Queue" = "Transparent" }
        CGPROGRAM
        #pragma surface surf Standard alpha:premul noshadow nolightmap nodynlightmap nometa
        #pragma target 3.0
        sampler2D _Smudge;
        half4 _Tint;
        half _Clear, _Edge;
        struct Input { float2 uv_Smudge; float3 viewDir; };
        void surf(Input IN, inout SurfaceOutputStandard o)
        {
            half smudge = tex2D(_Smudge, IN.uv_Smudge).r;
            half rim = pow(1 - saturate(abs(IN.viewDir.z)), 3);
            o.Albedo = _Tint.rgb * 0.5;
            o.Smoothness = 0.96 - smudge * 0.25;
            o.Alpha = lerp(_Clear, _Edge, rim) + smudge * 0.05;
        }
        ENDCG
    }
}
