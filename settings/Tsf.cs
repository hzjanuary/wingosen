using System;
using System.Runtime.InteropServices;

namespace NgoSen.Settings
{
    /// Tells every running copy of the input method to read its settings
    /// again: a global TSF compartment is shared by all processes, elevated
    /// and sandboxed ones included. Same GUID as SETTINGS_COMPARTMENT in
    /// crates/wingosen-tsf/src/service.rs.
    static class Tsf
    {
        static readonly Guid SettingsCompartment = new Guid("e4c81f5d-fcd7-439d-b220-ae29997eae1e");
        static readonly Guid ClsidThreadMgr = new Guid("529a9e6b-6587-4f23-ab9e-9c7d683e3c50");

        /// Returns false when TSF could not be reached; the setting is saved
        /// anyway and apps read it when they next start typing.
        public static bool NotifySettingsChanged()
        {
            try
            {
                var tm = (ITfThreadMgr)Activator.CreateInstance(Type.GetTypeFromCLSID(ClsidThreadMgr));
                tm.Activate(out var client);
                try
                {
                    tm.GetGlobalCompartment(out var mgr);
                    var g = SettingsCompartment;
                    mgr.GetCompartment(ref g, out var comp);
                    comp.GetValue(out var old);
                    // Any new value wakes the listeners; a counter keeps it new.
                    object next = unchecked((old is int n ? n : 0) + 1);
                    comp.SetValue(client, ref next);
                    return true;
                }
                finally
                {
                    tm.Deactivate();
                }
            }
            catch (COMException)
            {
                return false;
            }
            catch (InvalidCastException)
            {
                return false;
            }
        }

        [ComImport, Guid("aa80e801-2021-11d2-93e0-0060b067b86e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface ITfThreadMgr
        {
            void Activate(out uint clientId);
            void Deactivate();
            void CreateDocumentMgr(out IntPtr p);
            void EnumDocumentMgrs(out IntPtr p);
            void GetFocus(out IntPtr p);
            void SetFocus(IntPtr p);
            void AssociateFocus(IntPtr hwnd, IntPtr next, out IntPtr prev);
            void IsThreadFocus(out int focus);
            void GetFunctionProvider(ref Guid clsid, out IntPtr p);
            void EnumFunctionProviders(out IntPtr p);
            void GetGlobalCompartment(out ITfCompartmentMgr mgr);
        }

        [ComImport, Guid("7dcf57ac-18ad-438b-824d-979bffb74b7c"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface ITfCompartmentMgr
        {
            void GetCompartment(ref Guid guid, out ITfCompartment comp);
            void ClearCompartment(uint client, ref Guid guid);
            void EnumCompartments(out IntPtr e);
        }

        [ComImport, Guid("bb08f7a9-607a-4384-8623-056892b64371"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface ITfCompartment
        {
            void SetValue(uint client, [In] ref object value);
            void GetValue(out object value);
        }
    }
}
