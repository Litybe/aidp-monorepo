using System;
using System.Collections;
using System.IO;
using UnityEngine;

namespace Aidp.Playtest
{
    /// <summary>Captures d'ecran (ScreenCapture) en PNG. Sans fenetre (batchmode), la capture est sautee, jamais fatale.</summary>
    public static class ScreenshotService
    {
        /// <summary>Capture a la fin de la frame ; <paramref name="onDone"/> recoit true si le fichier existe.</summary>
        public static IEnumerator CaptureTo(string absolutePath, Action<bool> onDone, int maxWidth = PlaytestConstants.DefaultCaptureMaxWidth)
        {
            // WaitForEndOfFrame ne reprend jamais en batchmode (pas de fenetre) : le scenario resterait bloque hors de tout timeout.
            if (Application.isBatchMode)
            {
                onDone?.Invoke(false);
                yield break;
            }

            yield return new WaitForEndOfFrame();
            bool ok = false;
            Texture2D texture = null;
            try
            {
                if (Application.isBatchMode && SystemInfo.graphicsDeviceType == UnityEngine.Rendering.GraphicsDeviceType.Null)
                    throw new InvalidOperationException("no graphics device");
                texture = ScreenCapture.CaptureScreenshotAsTexture();
                if (texture != null)
                    texture = Downscale(texture, maxWidth);
                if (texture != null)
                {
                    AidpFileStore.WriteBytes(absolutePath, texture.EncodeToPNG());
                    ok = File.Exists(absolutePath);
                }
            }
            catch (Exception)
            {
                ok = false;
            }
            finally
            {
                if (texture != null)
                    UnityEngine.Object.Destroy(texture);
            }

            onDone?.Invoke(ok);
        }

        /// <summary>Reduit la texture a maxWidth (ratio garde, jamais agrandie) ; point si le facteur est un diviseur entier (pixel art net), sinon bilineaire. Detruit la source.</summary>
        private static Texture2D Downscale(Texture2D source, int maxWidth)
        {
            if (maxWidth <= 0 || source.width <= maxWidth)
                return source;
            int width = maxWidth;
            int height = Mathf.Max(1, Mathf.RoundToInt(source.height * (float)maxWidth / source.width));
            bool integerFactor = source.width % width == 0 && source.height % height == 0;
            source.filterMode = integerFactor ? FilterMode.Point : FilterMode.Bilinear;
            RenderTexture rt = RenderTexture.GetTemporary(width, height, 0, RenderTextureFormat.ARGB32);
            RenderTexture previous = RenderTexture.active;
            try
            {
                Graphics.Blit(source, rt);
                RenderTexture.active = rt;
                var result = new Texture2D(width, height, TextureFormat.RGBA32, false);
                result.ReadPixels(new Rect(0, 0, width, height), 0, 0);
                result.Apply();
                return result;
            }
            finally
            {
                RenderTexture.active = previous;
                RenderTexture.ReleaseTemporary(rt);
                UnityEngine.Object.Destroy(source);
            }
        }
    }
}
