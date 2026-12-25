using System;
using System.IO;

namespace Xat.Platform;

/// <summary>The errors that nobody handled, in the folder of the data of Xat.</summary>
static class CrashLog
{
    static readonly string Folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Xat");

    public static void Write(Exception? error)
    {
        try
        {
            Directory.CreateDirectory(Folder);
            File.AppendAllText(Path.Combine(Folder, "crash.log"), $"[{DateTime.Now:O}] {error}\n\n");
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // Without the log there is nowhere else to say it.
            System.Diagnostics.Debug.WriteLine(ex);
        }
    }
}
