using System;
using System.IO;
using System.Threading.Tasks;
using Microsoft.UI.Xaml.Media.Imaging;
using QRCoder;

namespace Xat.Views;

/// <summary>Draws a text as a QR code.</summary>
static class QrCode
{
    const int PixelsPerModule = 10;

    public static async Task<BitmapImage> Draw(string text)
    {
        using var generator = new QRCodeGenerator();
        using var data = generator.CreateQrCode(text, QRCodeGenerator.ECCLevel.M);
        using var png = new PngByteQRCode(data);
        using var stream = new MemoryStream(png.GetGraphic(PixelsPerModule));
        var image = new BitmapImage();
        // Awaited, never .Wait(): blocking here would deadlock the thread of the window.
        await image.SetSourceAsync(stream.AsRandomAccessStream());
        return image;
    }
}
