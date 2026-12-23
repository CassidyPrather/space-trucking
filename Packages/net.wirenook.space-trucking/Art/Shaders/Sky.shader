// The sky, one picture wrapped round everything. Two of them can fade into each other.
Shader "Space Trucking/Sky"
{
    Properties
    {
        [NoScaleOffset] _Sky ("Harbour sky", 2D) = "black" {}
        [NoScaleOffset] _Deep ("Open sky", 2D) = "black" {}
        _Blend ("Harbour to open", Range(0, 1)) = 0
        _Power ("Brightness", Range(0, 4)) = 1
        _Turn ("Turn", Range(0, 360)) = 0
    }
    SubShader
    {
        Tags { "Queue" = "Background" "RenderType" = "Background" "PreviewType" = "Skybox" }
        Cull Off ZWrite Off
        Pass
        {
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #pragma target 3.0
            #include "UnityCG.cginc"
            sampler2D _Sky, _Deep;
            float4 _Sky_TexelSize;
            float _Blend, _Power, _Turn;
            struct appdata { float4 vertex : POSITION; UNITY_VERTEX_INPUT_INSTANCE_ID };
            struct v2f { float4 pos : SV_POSITION; float3 way : TEXCOORD0; UNITY_VERTEX_OUTPUT_STEREO };
            v2f vert(appdata v)
            {
                v2f o;
                UNITY_SETUP_INSTANCE_ID(v);
                UNITY_INITIALIZE_OUTPUT(v2f, o);
                UNITY_INITIALIZE_VERTEX_OUTPUT_STEREO(o);
                o.pos = UnityObjectToClipPos(v.vertex);
                o.way = v.vertex.xyz;
                return o;
            }
            half4 frag(v2f i) : SV_Target
            {
                float3 d = normalize(i.way);
                float2 uv = float2(atan2(d.x, d.z) / 6.2831853 + 0.5 + _Turn / 360, asin(clamp(d.y, -1, 1)) / 3.14159265 + 0.5);
                float2 p = uv * _Sky_TexelSize.zw;
                float2 seam = floor(p + 0.5);
                float2 wide = max(min(fwidth(p), 4), 1e-3);
                uv = (seam + clamp((p - seam) / wide, -0.5, 0.5)) * _Sky_TexelSize.xy;
                float4 at = float4(uv, 0, 0); // no mips: the seam at the back would show
                return half4(lerp(tex2Dlod(_Sky, at).rgb, tex2Dlod(_Deep, at).rgb, _Blend) * _Power, 1);
            }
            ENDCG
        }
    }
}
