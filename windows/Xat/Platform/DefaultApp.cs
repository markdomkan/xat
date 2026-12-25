using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;

namespace Xat.Platform;

/// <summary>Opens files with the app that Windows has for them.</summary>
static class DefaultApp
{
    public static void Open(string path)
    {
        try
        {
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true })?.Dispose();
        }
        catch (Exception ex) when (ex is Win32Exception or FileNotFoundException)
        {
            // There is no app for this kind of file, or the user cancelled it: Windows has already said it.
            Debug.WriteLine(ex);
        }
    }
}
