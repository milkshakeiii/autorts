using UnityEngine;
using Steamworks;
using BrainCloud;
using System;
using System.Net;
using System.Collections.Generic;

public class NetworkSetup : MonoBehaviour
{
    public GameObject enableAfterAuthenticating;

    public static BrainCloudWrapper _bc;

    private byte[] m_SessionTicket = new byte[1024];
    private uint m_ticketSize;
    private HAuthTicket authTicket;

    private void Start()
    {
        InitializeBrainCloudWrapper();

        if (SteamManager.Initialized)
        {
            SignInWithSteam();
        }
        void SignInWithSteam()
        {
            SteamNetworkingIdentity identity = new();
            authTicket = SteamUser.GetAuthSessionTicket(m_SessionTicket, 1024, out m_ticketSize, ref identity);
        }
    }

    void Update()
    {
        if (authTicket != HAuthTicket.Invalid && m_ticketSize > 0)
        {
            authTicket = HAuthTicket.Invalid;
            AuthenticateWithSteam();
        }
    }

    void EnableRTT()
    {
        RTTConnectionType rttConnectionType = RTTConnectionType.WEBSOCKET;
        SuccessCallback successCallback = (response, cbObject) =>
        {
            Dictionary<string, object> jsonMessage = (Dictionary<string, object>)BrainCloud.JsonFx.Json.JsonReader.Deserialize(response);
            Dictionary<string, object> jsonData = (Dictionary<string, object>)jsonMessage["data"];

            string heartbeatSeconds = jsonData["heartbeatSeconds"].ToString();

            string logMessage = string.Join(" | ", new[] { heartbeatSeconds });
            Debug.Log(logMessage); // 30
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("[EnableRTT Failed] {0}  {1}  {2}", status, code, error));
        };

        _bc.RTTService.EnableRTT(successCallback, failureCallback, rttConnectionType);
    }

    public void InitializeBrainCloudWrapper()
    {
        // Initialize BrainCloud Wrapper Unity
        GameObject go = new GameObject();
        _bc = go.AddComponent<BrainCloudWrapper>();
        _bc.Init(); // extra data, such as: _appId, _secret and _appVersion, is taken from the brainCloud Unity Plugin.
        DontDestroyOnLoad(go); // keep the brainCloud game object through scene changes
    }

    private void AuthenticateWithSteam()
    {
        string steamId = SteamUser.GetSteamID().ToString();
        string authToken = BitConverter.ToString(m_SessionTicket, 0, (int)m_ticketSize).Replace("-", string.Empty);
        
        Debug.Log(" Steam username: " + SteamFriends.GetPersonaName());
        Debug.Log(" Steam ID: " + SteamUser.GetSteamID());
        Debug.Log(" Session Ticket: " + authToken);

        bool forceCreate = true;

        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("[Authenticate Success] {0}", response));
            enableAfterAuthenticating.SetActive(true);
            EnableRTT();
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("[Authenticate Failed] {0}  {1}  {2}", status, code, error));
        };

        _bc.AuthenticateSteam(
            steamId, authToken, forceCreate,
            successCallback, failureCallback);
    }
}
