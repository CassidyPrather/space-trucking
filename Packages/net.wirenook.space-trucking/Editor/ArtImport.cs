// How everything under Art/ is imported, so that no import setting is set by hand.

using UnityEditor;
using UnityEngine;

namespace Wirenook.SpaceTrucking.Editor
{
    public class ArtImport : AssetPostprocessor
    {
        private const string Art = "Packages/net.wirenook.space-trucking/Art/";

        public override uint GetVersion() { return 4; }

        private void OnPreprocessTexture()
        {
            if (!assetPath.StartsWith(Art)) return;
            TextureImporter t = (TextureImporter)assetImporter;
            string name = System.IO.Path.GetFileNameWithoutExtension(assetPath);
            bool normal = name.EndsWith("_n");
            bool sky = name.StartsWith("sky");
            bool light = assetPath.StartsWith(Art + "Light/");
            t.textureType = normal ? TextureImporterType.NormalMap : TextureImporterType.Default;
            t.sRGBTexture = !normal && !light && !name.EndsWith("_m");
            t.alphaSource = name.EndsWith("_m") ? TextureImporterAlphaSource.FromInput : TextureImporterAlphaSource.None;
            t.alphaIsTransparency = false;
            t.wrapMode = light ? TextureWrapMode.Clamp : TextureWrapMode.Repeat;
            t.filterMode = sky ? FilterMode.Bilinear : FilterMode.Trilinear;
            t.anisoLevel = light || sky ? 1 : 8;
            t.mipmapEnabled = !sky;
            t.mipmapFilter = TextureImporterMipFilter.KaiserFilter;
            t.maxTextureSize = 4096;
            // The small pictures are cheaper whole than they would look compressed.
            t.textureCompression = light ? TextureImporterCompression.CompressedHQ : TextureImporterCompression.Uncompressed;
        }

        private void OnPreprocessModel()
        {
            if (!assetPath.StartsWith(Art)) return;
            ModelImporter m = (ModelImporter)assetImporter;
            m.importCameras = m.importLights = m.importAnimation = m.importBlendShapes = false;
            m.animationType = ModelImporterAnimationType.None;
            m.addCollider = m.isReadable = m.generateSecondaryUV = false;
            m.meshCompression = ModelImporterMeshCompression.Off;
            m.importNormals = ModelImporterNormals.Import;
            m.importTangents = ModelImporterTangents.CalculateMikk;
            m.materialImportMode = ModelImporterMaterialImportMode.ImportStandard;
            m.materialLocation = ModelImporterMaterialLocation.InPrefab;
            m.preserveHierarchy = true;
            m.useFileScale = true;
            m.globalScale = 1f;
        }
    }
}
