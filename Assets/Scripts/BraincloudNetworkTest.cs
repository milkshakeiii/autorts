using UnityEngine;
using Steamworks;
using BrainCloud;
using System;
using System.Net;
using System.Collections;
using System.Collections.Generic;
using TMPro;
using BrainCloud.JsonFx.Json;
using System.Text;

public class BraincloudNetworkTest : MonoBehaviour
{
    public TMP_Text ratingText;
    public TMP_Text statusText;

    public GameObject enableAfterAuthenticating;
    public GameObject enableAfterRatingRetrieved;

    private byte[] m_SessionTicket = new byte[1024];
    private uint m_ticketSize;
    private HAuthTicket authTicket;

    private int rating;
    private BrainCloudWrapper _bc;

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
            enableAfterAuthenticating.SetActive(true);
            GetCurrentMMR();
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


    private void GetCurrentMMR()
    {
        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
            Dictionary<string, object> jsonMessage = (Dictionary<string, object>)BrainCloud.JsonFx.Json.JsonReader.Deserialize(response);
            Dictionary<string, object> jsonData = (Dictionary<string, object>)jsonMessage["data"];
            Dictionary<string, object> stats = (Dictionary<string, object>)jsonData["statistics"];
            rating = (int)stats["mmr"];
            ratingText.text = "Your rating: " + rating.ToString();
            enableAfterRatingRetrieved.SetActive(true);
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        _bc.PlayerStatisticsService.ReadAllUserStats(successCallback, failureCallback);
    }

    private Dictionary<string, object> MatchmakingAlgo()
    {
        Dictionary<string, object> algo = new()
        {
            { "strategy", "ranged-absolute" },
            { "alignment", "center" },
            { "ranges", new object[] {100f, 200f, 2000f} }
        };

        return algo;
    }

    public void FindGame()
    {
        string lobbyType = "1v1";
        int maxSteps = 3;
        string[] otherUserCxIds = { };

        Dictionary<string, object> algo = MatchmakingAlgo();

        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        _bc.RTTService.RegisterRTTLobbyCallback(OnLobbyCallback);
        _bc.LobbyService.FindOrCreateLobby(
            lobbyType,
            rating,
            maxSteps,
            algo,
            new Dictionary<string, object>(),
            true,
            new Dictionary<string, object>(),
            null,
            new Dictionary<string, object>(),
            otherUserCxIds,
            successCallback,
            failureCallback,
            null
        );

        statusText.text = "Connecting...";
    }

    private RelayConnectOptions connectOptions = new RelayConnectOptions();
    // Change this to try different connection type
    private RelayConnectionType connectionType = RelayConnectionType.UDP;

    private void OnLobbyCallback(string jsonResponse)
    {
        var response =
            JsonReader.Deserialize<Dictionary<string, object>>(jsonResponse);
        Debug.Log("OnLobbyCallback: " + jsonResponse);
        statusText.text = response["operation"] as string;
        Dictionary<string, object> data = response["data"] as Dictionary<string, object>;
        if (response["operation"] as string == "ROOM_PROGRESS")
        {
            statusText.text = data["msg"] as string + "...";
        }

        switch (response["operation"] as string)
        {
            case "DISBANDED":
                var reason = data["reason"]
                    as Dictionary<string, object>;
                var reasonCode = (int)reason["code"];
                if (reasonCode == ReasonCodes.RTT_ROOM_READY)
                    ConnectToRelay();
                else
                    OnFailed(0, 0, "DISBANDED != RTT_ROOM_READY", null);
                break;

            // ROOM_READY contains information on how to connect to the 
            // relay server.
            case "ROOM_READY":
                var connectData = data["connectData"]
                    as Dictionary<string, object>;
                var ports = connectData["ports"]
                    as Dictionary<string, object>;

                connectOptions.ssl = false;
                connectOptions.host = connectData["address"] as string;

                if (connectionType == RelayConnectionType.WEBSOCKET)
                    connectOptions.port = (int)ports["ws"];
                else if (connectionType == RelayConnectionType.TCP)
                    connectOptions.port = (int)ports["tcp"];
                else if (connectionType == RelayConnectionType.UDP)
                    connectOptions.port = (int)ports["udp"];

                connectOptions.passcode = data["passcode"] as string;
                connectOptions.lobbyId = data["lobbyId"] as string;
                break;
        }
    }

    private void ConnectToRelay()
    {
        _bc.RelayService.RegisterSystemCallback(SystemCallback);
        _bc.RelayService.RegisterRelayCallback(OnRelayCallback);
        _bc.RelayService.Connect(connectionType, connectOptions, OnRelayConnected, OnFailed);
    }

    private void OnRelayCallback(short netid, byte[] data)
    {
        string message = Encoding.ASCII.GetString(data, 0, data.Length);
        Debug.Log(netid.ToString() + " relayCallback: " + message);
    }

    private void OnFailed(int status, int reasonCode,
                     string jsonError, object cbObject)
    {
        Debug.Log("Error: " + jsonError);
        statusText.text = "Failed to connect";
    }

    private void OnRelayConnected(string jsonResponse, object cbObject)
    {
        Debug.Log("On Relay Connected");
        statusText.text = "Relay connected...";

        StartCoroutine(SayHelloRepeatedly());
    }

    private IEnumerator SayHelloRepeatedly()
    {
        while (true)
        {
            yield return new WaitForSeconds(5);
            short myNetId = _bc.RelayService.GetNetIdForProfileId(
            _bc.Client.AuthenticationService.ProfileId);
            byte[] bytes = Encoding.ASCII.GetBytes("Hello World!");
            _bc.RelayService.Send(bytes, (ulong)myNetId, true, true,
                                 BrainCloudRelay.CHANNEL_HIGH_PRIORITY_1);
        }
    }

    private void SystemCallback(string json)
    {
        Console.WriteLine("systemCallback: " + json);
    }
}
